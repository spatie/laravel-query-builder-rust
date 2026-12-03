use super::value::{ParseString, expression};
use crate::{Error, Result, Value, col};
use laravel::db::Condition;

/// Comparison used by an operator filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOperator {
    /// Equal, including SQL null equality.
    Equal,
    /// Not equal, including SQL null inequality.
    NotEqual,
    /// Strictly less than.
    LessThan,
    /// Strictly greater than.
    GreaterThan,
    /// Less than or equal.
    LessThanOrEqual,
    /// Greater than or equal.
    GreaterThanOrEqual,
    /// Read the comparison prefix from each request value; default to equality.
    Dynamic,
}

impl FilterOperator {
    pub(super) fn condition(
        self,
        column: &str,
        value: Value,
        parse_string: Option<ParseString>,
    ) -> Result<Condition> {
        let (operator, value) = self.resolve(value)?;
        if value.is_null() && !matches!(operator, Self::Equal | Self::NotEqual) {
            return Err(Error::OrderedNullComparison);
        }
        let column = col(column);
        let value = expression(value, parse_string)?;
        Ok(match operator {
            Self::Equal => column.eq(value),
            Self::NotEqual => column.ne(value),
            Self::LessThan => column.lt(value),
            Self::GreaterThan => column.gt(value),
            Self::LessThanOrEqual => column.le(value),
            Self::GreaterThanOrEqual => column.ge(value),
            Self::Dynamic => unreachable!("resolve always selects a concrete operator"),
        })
    }

    fn resolve(self, value: Value) -> Result<(Self, Value)> {
        if !matches!(self, Self::Dynamic) {
            return Ok((self, value));
        }
        if value.is_null() {
            return Ok((Self::Equal, value));
        }
        let text = value.as_str().ok_or(Error::InvalidDynamicOperator)?;
        for (prefix, operator) in [
            ("<=", Self::LessThanOrEqual),
            (">=", Self::GreaterThanOrEqual),
            ("<>", Self::NotEqual),
            ("<", Self::LessThan),
            (">", Self::GreaterThan),
            ("=", Self::Equal),
        ] {
            if let Some(text) = text.strip_prefix(prefix) {
                return Ok((
                    operator,
                    if text.is_empty() {
                        Value::Null
                    } else {
                        Value::String(text.into())
                    },
                ));
            }
        }
        Ok((Self::Equal, value))
    }
}
