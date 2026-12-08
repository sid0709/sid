//! The filter of `notion_query`, applied to the rows read. It takes the flat form
//! `{"property": "Status", "equals": "Done"}` and the nested form of Notion's public API,
//! `{"property": "Status", "status": {"equals": "Done"}}`. The rows are filtered here, because the
//! filter syntax of Notion's own query is not one this module has seen run.

use serde_json::{Map, Value};

const USAGE: &str = "Unsupported filter. Use {\"property\": name, \"equals\" | \"does_not_equal\" | \
     \"contains\" | \"does_not_contain\" | \"starts_with\" | \"ends_with\": text}, or \
     {\"property\": name, \"is_empty\": true}.";

#[derive(Clone, Copy)]
enum Operator {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
}

const OPERATORS: [(&str, Operator); 8] = [
    ("equals", Operator::Equals),
    ("does_not_equal", Operator::NotEquals),
    ("contains", Operator::Contains),
    ("does_not_contain", Operator::NotContains),
    ("starts_with", Operator::StartsWith),
    ("ends_with", Operator::EndsWith),
    ("is_empty", Operator::IsEmpty),
    ("is_not_empty", Operator::IsNotEmpty),
];

pub(super) struct Filter {
    property: Option<String>,
    operator: Operator,
    text: String,
}

pub(super) fn parse_filter(filter: Option<&Value>) -> Result<Option<Filter>, String> {
    let Some(filter) = filter.filter(|filter| !filter.is_null()) else {
        return Ok(None);
    };
    let object = filter.as_object().ok_or(USAGE)?;
    let property = object
        .get("property")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (operator, argument) = find_operator(object)
        .or_else(|| {
            object
                .values()
                .filter_map(Value::as_object)
                .find_map(find_operator)
        })
        .ok_or(USAGE)?;
    let text = match argument {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(_) => String::new(),
        _ => return Err(USAGE.into()),
    };
    Ok(Some(Filter {
        property,
        operator,
        text,
    }))
}

fn find_operator(object: &Map<String, Value>) -> Option<(Operator, &Value)> {
    OPERATORS
        .iter()
        .find_map(|(name, operator)| Some((*operator, object.get(*name)?)))
}

impl Operator {
    /// Whether a field (and the text asked for, both lowercase) satisfies the operator, before
    /// a negative operator turns the answer round.
    fn holds(self, field: &str, wanted: &str) -> bool {
        match self {
            Self::Equals | Self::NotEquals => field == wanted,
            Self::Contains | Self::NotContains => field.contains(wanted),
            Self::StartsWith => field.starts_with(wanted),
            Self::EndsWith => field.ends_with(wanted),
            Self::IsEmpty | Self::IsNotEmpty => !field.is_empty(),
        }
    }

    fn negated(self) -> bool {
        matches!(self, Self::NotEquals | Self::NotContains | Self::IsEmpty)
    }
}

impl Filter {
    /// The property the filter names, when it names one.
    pub(super) fn property(&self) -> Option<&str> {
        self.property.as_deref()
    }

    /// Whether a row, as its fields by name, passes.
    pub(super) fn passes(&self, fields: &Map<String, Value>) -> bool {
        let wanted = self.text.to_lowercase();
        let texts: Vec<String> = match &self.property {
            Some(name) => {
                let found: Vec<String> = fields
                    .iter()
                    .filter(|(key, _)| key.eq_ignore_ascii_case(name))
                    .map(|(_, value)| value.as_str().unwrap_or("").to_lowercase())
                    .collect();
                if found.is_empty() {
                    vec![String::new()]
                } else {
                    found
                }
            }
            None => fields
                .values()
                .map(|value| value.as_str().unwrap_or("").to_lowercase())
                .collect(),
        };
        texts
            .iter()
            .any(|field| self.operator.holds(field, &wanted))
            != self.operator.negated()
    }
}
