use crate::{Error, Result, Value, request::booleans};
use laravel::db::{self, Expr};

pub(super) type ParseString = fn(&str) -> Result<Expr>;

pub(super) fn expression(value: Value, parse_string: Option<ParseString>) -> Result<Expr> {
    Ok(match value {
        Value::Null => db::expr(None::<String>),
        Value::Bool(value) => db::expr(value),
        Value::String(value) if let Some(parse) = parse_string => return parse(&value),
        Value::String(value) => db::expr(value),
        Value::Number(value) if value.is_i64() => db::expr(value.as_i64()),
        Value::Number(value) if value.is_u64() => db::expr(value.as_u64()),
        Value::Number(value) => db::expr(value.as_f64()),
        _ => return Err(Error::ExpectedScalar),
    })
}

pub(super) fn extend_ignored(ignored: &mut Vec<Value>, values: impl IntoIterator<Item = Value>) {
    for value in values {
        match value {
            Value::Array(values) => extend_ignored(ignored, values),
            value => ignored.push(booleans(value)),
        }
    }
}

pub(super) fn resolve(
    value: Value,
    delimiter: &str,
    ignored: &[Value],
    nullable: bool,
    preserve_strings: bool,
) -> Option<Value> {
    match value {
        Value::String(ref text) if !delimiter.is_empty() && text.contains(delimiter) => resolve(
            Value::Array(text.split(delimiter).map(|text| text.into()).collect()),
            "",
            ignored,
            nullable,
            preserve_strings,
        ),
        Value::Array(values) => {
            let values: Vec<_> = values
                .into_iter()
                .filter_map(|value| resolve(value, delimiter, ignored, nullable, preserve_strings))
                .collect();
            (!values.is_empty()).then_some(Value::Array(values))
        }
        Value::Object(values) => {
            let values: serde_json::Map<_, _> = values
                .into_iter()
                .filter_map(|(key, value)| {
                    resolve(value, delimiter, ignored, nullable, preserve_strings)
                        .map(|value| (key, value))
                })
                .collect();
            (!values.is_empty()).then_some(Value::Object(values))
        }
        value => {
            let normalized = match value.as_str() {
                Some("true") => &Value::Bool(true),
                Some("false") => &Value::Bool(false),
                _ => &value,
            };
            if ignored.contains(normalized) || (value.is_null() && !nullable) {
                return None;
            }
            Some(if nullable && value.as_str() == Some("") {
                Value::Null
            } else if preserve_strings {
                value
            } else {
                booleans(value)
            })
        }
    }
}
