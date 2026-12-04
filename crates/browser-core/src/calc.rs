const MAX_INPUT_CHARS: usize = 200;
const MAX_MAGNITUDE: f64 = 1e15;
/// Smaller non-zero results would print hundreds of leading zeros.
const MIN_MAGNITUDE: f64 = 1e-12;

/// The answer to an arithmetic expression or unit conversion, or `None`. Bare numbers and
/// words stay searches.
pub fn instant_answer(input: &str) -> Option<String> {
    let input = input.trim();
    if input.chars().count() > MAX_INPUT_CHARS || is_iso_date(input) {
        return None;
    }
    match evaluate(input) {
        Some(value) => finish(value),
        None => convert(input),
    }
}

/// Rejects results that are not finite, or too large or too small to be useful.
fn finish(value: f64) -> Option<String> {
    let magnitude = value.abs();
    (value.is_finite()
        && magnitude <= MAX_MAGNITUDE
        && (magnitude == 0.0 || magnitude >= MIN_MAGNITUDE))
        .then(|| format_number(value))
}

/// `2024-12-04` is a date, not a subtraction.
fn is_iso_date(input: &str) -> bool {
    let parts: Vec<&str> = input.split('-').collect();
    matches!(parts.as_slice(), [year, month, day]
        if year.len() == 4
            && (1..=2).contains(&month.len())
            && (1..=2).contains(&day.len())
            && parts.iter().all(|part| part.bytes().all(|byte| byte.is_ascii_digit())))
}

/// Ten significant digits at most, with trailing zeros removed.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs().log10().floor() as i32;
    let decimals = (9 - magnitude).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Arithmetic must contain a binary operator or a function call, so `42` is not a calculation.
fn evaluate(input: &str) -> Option<f64> {
    let mut parser = Parser {
        text: input.as_bytes(),
        pos: 0,
        operations: 0,
    };
    let value = parser.expression()?;
    (parser.peek().is_none() && parser.operations > 0).then_some(value)
}

struct Parser<'a> {
    text: &'a [u8],
    pos: usize,
    /// Binary operators and function calls read so far.
    operations: usize,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.text.get(self.pos).is_some_and(u8::is_ascii_whitespace) {
            self.pos += 1;
        }
        self.text.get(self.pos).copied()
    }

    /// Consumes the next byte if it is one of `ops`, counting it as a binary operator.
    fn operator(&mut self, ops: &[u8]) -> Option<u8> {
        let op = self.peek().filter(|op| ops.contains(op))?;
        self.pos += 1;
        self.operations += 1;
        Some(op)
    }

    fn consume(&mut self, byte: u8) -> Option<()> {
        if self.peek()? != byte {
            return None;
        }
        self.pos += 1;
        Some(())
    }

    // expression := term (('+' | '-') term)*
    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        while let Some(op) = self.operator(b"+-") {
            let rhs = self.term()?;
            value = if op == b'+' { value + rhs } else { value - rhs };
        }
        Some(value)
    }

    // term := unary (('*' | '/' | '%') unary)*
    fn term(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        while let Some(op) = self.operator(b"*/%") {
            let rhs = self.unary()?;
            value = match op {
                b'*' => value * rhs,
                b'/' => value / rhs,
                _ => value % rhs,
            };
        }
        Some(value)
    }

    // unary := ('+' | '-') unary | power
    fn unary(&mut self) -> Option<f64> {
        match self.peek()? {
            b'-' => {
                self.pos += 1;
                Some(-self.unary()?)
            }
            b'+' => {
                self.pos += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    // power := primary ('^' unary)?, so 2^3^2 is 2^(3^2) and 2^-1 is 0.5
    fn power(&mut self) -> Option<f64> {
        let base = self.primary()?;
        if self.operator(b"^").is_none() {
            return Some(base);
        }
        Some(base.powf(self.unary()?))
    }

    // primary := number | 'pi' | 'e' | 'sqrt' '(' expression ')' | '(' expression ')'
    fn primary(&mut self) -> Option<f64> {
        match self.peek()? {
            b'(' => {
                self.pos += 1;
                let value = self.expression()?;
                self.consume(b')')?;
                Some(value)
            }
            b'0'..=b'9' | b'.' => self.number(),
            byte if byte.is_ascii_alphabetic() => self.name(),
            _ => None,
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while self
            .text
            .get(self.pos)
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
        {
            self.pos += 1;
        }
        std::str::from_utf8(&self.text[start..self.pos])
            .ok()?
            .parse()
            .ok()
    }

    fn name(&mut self) -> Option<f64> {
        let start = self.pos;
        while self.text.get(self.pos).is_some_and(u8::is_ascii_alphabetic) {
            self.pos += 1;
        }
        let name = std::str::from_utf8(&self.text[start..self.pos])
            .ok()?
            .to_ascii_lowercase();
        match name.as_str() {
            "pi" => Some(std::f64::consts::PI),
            "e" => Some(std::f64::consts::E),
            "sqrt" => {
                self.consume(b'(')?;
                let value = self.expression()?;
                self.consume(b')')?;
                self.operations += 1;
                Some(value.sqrt())
            }
            _ => None,
        }
    }
}

/// Names, canonical symbol, and size in the category's base unit (metre, gram, litre, byte
/// or second).
type Unit = (&'static [&'static str], &'static str, f64);

const LENGTH: &[Unit] = &[
    (&["m", "meter", "meters", "metre", "metres"], "m", 1.0),
    (&["km", "kilometer", "kilometers"], "km", 1e3),
    (&["cm"], "cm", 0.01),
    (&["mm"], "mm", 0.001),
    (&["mi", "mile", "miles"], "mi", 1609.344),
    (&["yd", "yard", "yards"], "yd", 0.9144),
    (&["ft", "foot", "feet"], "ft", 0.3048),
    (&["inch", "inches"], "in", 0.0254),
];

const MASS: &[Unit] = &[
    (&["g", "gram", "grams"], "g", 1.0),
    (&["kg", "kilogram", "kilograms"], "kg", 1e3),
    (&["mg"], "mg", 0.001),
    (&["lb", "lbs", "pound", "pounds"], "lb", 453.59237),
    (&["oz", "ounce", "ounces"], "oz", 28.349523125),
];

const VOLUME: &[Unit] = &[
    (&["l", "liter", "liters", "litre", "litres"], "l", 1.0),
    (&["ml"], "ml", 0.001),
    (&["gal", "gallon", "gallons"], "gal", 3.785411784),
    (&["cup", "cups"], "cup", 0.236588),
];

const DATA: &[Unit] = &[
    (&["b", "byte", "bytes"], "B", 1.0),
    (&["kb"], "KB", 1e3),
    (&["mb"], "MB", 1e6),
    (&["gb"], "GB", 1e9),
    (&["tb"], "TB", 1e12),
];

const TIME: &[Unit] = &[
    (&["s", "sec", "secs", "second", "seconds"], "s", 1.0),
    (&["min", "mins", "minute", "minutes"], "min", 60.0),
    (&["h", "hr", "hrs", "hour", "hours"], "h", 3600.0),
    (&["day", "days"], "day", 86400.0),
    (&["week", "weeks"], "week", 604800.0),
];

const LINEAR: &[(Category, &[Unit])] = &[
    (Category::Length, LENGTH),
    (Category::Mass, MASS),
    (Category::Volume, VOLUME),
    (Category::Data, DATA),
    (Category::Time, TIME),
];

/// Names, canonical symbol, and scale. Temperature scales are not proportional, so they
/// convert through Celsius.
const TEMPERATURES: &[(&[&str], &str, Scale)] = &[
    (&["c", "celsius", "°c"], "°C", Scale::Celsius),
    (&["f", "fahrenheit", "°f"], "°F", Scale::Fahrenheit),
    (&["k", "kelvin"], "K", Scale::Kelvin),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Category {
    Length,
    Mass,
    Volume,
    Data,
    Time,
}

#[derive(Clone, Copy)]
enum Scale {
    Celsius,
    Fahrenheit,
    Kelvin,
}

impl Scale {
    fn to_celsius(self, value: f64) -> f64 {
        match self {
            Self::Celsius => value,
            Self::Fahrenheit => (value - 32.0) * 5.0 / 9.0,
            Self::Kelvin => value - 273.15,
        }
    }

    fn celsius_to(self, celsius: f64) -> f64 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
            Self::Kelvin => celsius + 273.15,
        }
    }
}

enum Measure {
    /// Size in the category's base unit.
    Linear(Category, f64),
    Temperature(Scale),
}

/// Finds a unit by any of its names, returning its canonical symbol and how to convert it.
fn measure(name: &str) -> Option<(&'static str, Measure)> {
    LINEAR
        .iter()
        .find_map(|&(category, units)| {
            let &(_, symbol, size) = units.iter().find(|(names, ..)| names.contains(&name))?;
            Some((symbol, Measure::Linear(category, size)))
        })
        .or_else(|| {
            TEMPERATURES
                .iter()
                .find(|(names, ..)| names.contains(&name))
                .map(|&(_, symbol, scale)| (symbol, Measure::Temperature(scale)))
        })
}

/// Splits `5kg` or `5 kg` into the amount and the unit name.
fn split_amount(source: &str) -> Option<(f64, &str)> {
    let unit_start = source
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-') || c.is_whitespace()))
        .unwrap_or(source.len());
    let amount: f64 = source[..unit_start].trim().parse().ok()?;
    Some((amount, source[unit_start..].trim()))
}

/// `<number> <unit> to <unit>`, or `in` in place of `to`.
fn convert(input: &str) -> Option<String> {
    let input = input.to_ascii_lowercase();
    let (source, target) = input
        .split_once(" to ")
        .or_else(|| input.split_once(" in "))?;
    let (amount, unit) = split_amount(source.trim())?;
    // `in` is also the separator, so the bare word only means inches as the target.
    let target = match target.trim() {
        "in" => "inch",
        other => other,
    };
    let (_, source_measure) = measure(unit)?;
    let (symbol, target_measure) = measure(target)?;
    let value = match (source_measure, target_measure) {
        (Measure::Linear(category, size), Measure::Linear(other, target_size))
            if category == other =>
        {
            amount * size / target_size
        }
        (Measure::Temperature(from), Measure::Temperature(to)) => {
            to.celsius_to(from.to_celsius(amount))
        }
        _ => return None,
    };
    finish(value).map(|text| format!("{text} {symbol}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_follows_precedence_and_associativity() {
        assert_eq!(instant_answer("2+2").as_deref(), Some("4"));
        assert_eq!(instant_answer("  (1+2)*3  ").as_deref(), Some("9"));
        assert_eq!(instant_answer("2^10").as_deref(), Some("1024"));
        assert_eq!(instant_answer("2^3^2").as_deref(), Some("512"));
        assert_eq!(instant_answer("-3*-2").as_deref(), Some("6"));
        assert_eq!(instant_answer("10 % 3").as_deref(), Some("1"));
        assert_eq!(instant_answer("sqrt(16)+1").as_deref(), Some("5"));
        assert_eq!(instant_answer("-2^2").as_deref(), Some("-4"));
        assert_eq!(instant_answer("2^-1").as_deref(), Some("0.5"));
        assert_eq!(instant_answer(".5+.5").as_deref(), Some("1"));
    }

    #[test]
    fn results_keep_ten_significant_digits_without_trailing_zeros() {
        assert_eq!(instant_answer("1/3").as_deref(), Some("0.3333333333"));
        assert_eq!(instant_answer("0.1+0.2").as_deref(), Some("0.3"));
        assert_eq!(instant_answer("pi*2").as_deref(), Some("6.283185307"));
        assert_eq!(instant_answer("0*-1").as_deref(), Some("0"));
    }

    #[test]
    fn bare_numbers_and_words_are_not_calculations() {
        for input in ["42", "-5", "+7", "(5)", "pi", "e", "-pi", "hello+world"] {
            assert_eq!(instant_answer(input), None, "{input}");
        }
    }

    #[test]
    fn malformed_and_non_finite_results_are_rejected() {
        for input in [
            "2+", "2 3", "2*(3", "1e5+1", "2 pi", "1/0", "0/0", "sqrt(-1)",
        ] {
            assert_eq!(instant_answer(input), None, "{input}");
        }
    }

    #[test]
    fn dates_and_tiny_results_are_not_answers() {
        assert_eq!(instant_answer("2024-12-04"), None);
        assert_eq!(instant_answer("2^-1000"), None);
        assert_eq!(instant_answer("5-3").as_deref(), Some("2"));
    }

    #[test]
    fn results_above_a_quadrillion_are_rejected() {
        assert_eq!(
            instant_answer("999999999999999+1").as_deref(),
            Some("1000000000000000")
        );
        assert_eq!(instant_answer("1000000000000000+1"), None);
        assert_eq!(instant_answer("10^20"), None);
    }

    #[test]
    fn inputs_over_200_characters_are_ignored() {
        let longest = format!("{}1", "1+".repeat(99));
        assert_eq!(longest.chars().count(), 199);
        assert_eq!(instant_answer(&longest).as_deref(), Some("100"));
        assert_eq!(instant_answer(&format!("{longest}+0")), None);
    }

    #[test]
    fn unit_conversions_use_canonical_symbols() {
        assert_eq!(
            instant_answer("10 km to mi").as_deref(),
            Some("6.213711922 mi")
        );
        assert_eq!(
            instant_answer("1 kg to lb").as_deref(),
            Some("2.204622622 lb")
        );
        assert_eq!(
            instant_answer("5kg to lb").as_deref(),
            Some("11.02311311 lb")
        );
        assert_eq!(instant_answer("100 c to f").as_deref(), Some("212 °F"));
        assert_eq!(instant_answer("100 °C to K").as_deref(), Some("373.15 K"));
        assert_eq!(
            instant_answer("100 f in c").as_deref(),
            Some("37.77777778 °C")
        );
        assert_eq!(instant_answer("1 gb to mb").as_deref(), Some("1000 MB"));
        assert_eq!(instant_answer("2 hours to min").as_deref(), Some("120 min"));
        assert_eq!(instant_answer("1 cup to ml").as_deref(), Some("236.588 ml"));
        assert_eq!(instant_answer("5 MIN in S").as_deref(), Some("300 s"));
    }

    #[test]
    fn conversions_need_one_category_and_a_known_unit() {
        assert_eq!(instant_answer("5 km to kg"), None);
        assert_eq!(instant_answer("100 c to km"), None);
        assert_eq!(instant_answer("5 furlongs to m"), None);
        assert_eq!(instant_answer("5 km to"), None);
        assert_eq!(instant_answer("km to mi"), None);
        assert_eq!(instant_answer("5 kg lb"), None);
    }

    #[test]
    fn bare_in_is_inches_only_as_the_target() {
        assert_eq!(instant_answer("3 ft to in").as_deref(), Some("36 in"));
        assert_eq!(instant_answer("1 in to cm"), None);
    }
}
