//! A size of memory as Chrome's task manager tells it (`ui::FormatBytes`), on the task manager's
//! page and popup and on a tab's card alike, so that one task reads the same everywhere.
//!
//! A kilobyte is 1,024 bytes. The unit is the one a size has passed the start of: kilobytes from
//! 3 KB, megabytes from 2 MB, gigabytes from 1 GB. There is one decimal while the number is under
//! 100 and none from there: "646 MB", "50.7 MB", "1.2 GB".

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// How many bytes a size has to reach to be told in the unit after the one it is in.
const STARTS: [u64; 4] = [3 << 10, 2 << 20, 1 << 30, 1 << 40];

/// `bytes` with its unit. Below zero reads as 0: a size not measured yet is for the caller to say.
pub(crate) fn format_bytes(bytes: i64) -> String {
    let bytes = bytes.max(0) as u64;
    let unit = STARTS.iter().take_while(|start| bytes >= **start).count();
    let amount = bytes as f64 / 1024f64.powi(unit as i32);
    let decimals = usize::from(bytes != 0 && unit != 0 && amount < 100.);
    format!("{} {}", grouped(amount, decimals), UNITS[unit])
}

/// `amount` with `decimals` decimals and a comma between its thousands.
fn grouped(amount: f64, decimals: usize) -> String {
    let text = format!("{amount:.decimals$}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::with_capacity(text.len() + whole.len() / 3);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: i64 = 1 << 20;

    #[test]
    fn a_size_is_told_in_the_unit_it_has_passed_the_start_of() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(-5), "0 B");
        assert_eq!(format_bytes(2047), "2,047 B");
        assert_eq!(format_bytes(3 << 10), "3.0 KB");
        assert_eq!(format_bytes(1_500_000), "1,465 KB");
        assert_eq!(format_bytes(2 * MIB), "2.0 MB");
        assert_eq!(format_bytes(1 << 30), "1.0 GB");
        assert_eq!(format_bytes(3 << 40), "3.0 TB");
    }

    #[test]
    fn there_is_a_decimal_under_a_hundred_and_none_from_there() {
        assert_eq!(format_bytes(646 * MIB), "646 MB");
        assert_eq!(format_bytes(100 * MIB), "100 MB");
        assert_eq!(format_bytes(53_163_212), "50.7 MB");
        assert_eq!(format_bytes(41 * MIB + MIB / 5), "41.2 MB");
        assert_eq!(format_bytes(1536 * MIB), "1.5 GB");
        assert_eq!(format_bytes(1023 * MIB), "1,023 MB");
    }

    #[test]
    fn the_thousands_of_a_number_are_set_apart() {
        assert_eq!(grouped(1234567.0, 0), "1,234,567");
        assert_eq!(grouped(999.0, 0), "999");
        assert_eq!(grouped(1000.0, 0), "1,000");
        assert_eq!(grouped(1234.56, 1), "1,234.6");
        assert_eq!(grouped(0.0, 0), "0");
    }
}
