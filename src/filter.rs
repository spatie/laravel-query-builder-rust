use crate::{Builder, Config, Error, Result, Value, col, request::scalar};
use laravel::{
    db::{self, Condition},
    model::Column,
};
use std::{any::type_name, fmt, str::FromStr, sync::Arc};

mod operator;
mod value;

pub use operator::FilterOperator;

type Filter<M> = Arc<dyn Fn(Builder<M>, &Value) -> Result<Builder<M>> + Send + Sync>;

enum Kind<M> {
    Exact,
    Text(Arc<dyn Fn(&str) -> Condition + Send + Sync>),
    Operator(FilterOperator, bool),
    Custom(Filter<M>),
}

/// A public filter name and its SQL or callback behavior.
///
/// Clones share callback captures, but keep independent settings.
#[must_use]
pub struct AllowedFilter<M = ()> {
    pub(crate) name: String,
    internal: String,
    kind: Kind<M>,
    default: Option<Value>,
    parse_string: Option<value::ParseString>,
    ignored: Vec<Value>,
    nullable: bool,
    delimiter: Option<String>,
}

impl<M> fmt::Debug for AllowedFilter<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AllowedFilter")
            .field("name", &self.name)
            .field("internal", &self.internal)
            .field("nullable", &self.nullable)
            .field("delimiter", &self.delimiter)
            .finish_non_exhaustive()
    }
}

impl<M> Clone for AllowedFilter<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            internal: self.internal.clone(),
            kind: match &self.kind {
                Kind::Exact => Kind::Exact,
                Kind::Text(condition) => Kind::Text(Arc::clone(condition)),
                Kind::Operator(operator, any) => Kind::Operator(*operator, *any),
                Kind::Custom(callback) => Kind::Custom(Arc::clone(callback)),
            },
            default: self.default.clone(),
            parse_string: self.parse_string,
            ignored: self.ignored.clone(),
            nullable: self.nullable,
            delimiter: self.delimiter.clone(),
        }
    }
}

impl<M: 'static> AllowedFilter<M> {
    fn new(name: impl Into<String>, kind: Kind<M>) -> Self {
        let name = name.into();
        Self {
            internal: name.clone(),
            name,
            kind,
            default: None,
            parse_string: None,
            ignored: vec![],
            nullable: false,
            delimiter: None,
        }
    }

    /// Match a scalar with equality, or any member of a list.
    pub fn exact(name: impl Into<String>) -> Self {
        Self::new(name, Kind::Exact)
    }

    /// Match literal text anywhere in a typed column, escaping SQL wildcards.
    pub fn partial<C: 'static>(name: impl Into<String>, column: Column<C, String>) -> Self {
        Self::new(
            name,
            Kind::Text(Arc::new(move |text| column.contains(text))),
        )
    }

    /// Match a literal prefix in a typed text column.
    pub fn begins_with<C: 'static>(name: impl Into<String>, column: Column<C, String>) -> Self {
        Self::new(
            name,
            Kind::Text(Arc::new(move |text| column.starts_with(text))),
        )
    }

    /// Match a literal suffix in a typed text column.
    pub fn ends_with<C: 'static>(name: impl Into<String>, column: Column<C, String>) -> Self {
        Self::new(
            name,
            Kind::Text(Arc::new(move |text| column.ends_with(text))),
        )
    }

    /// Compare values with the given operator, combining list members with AND.
    pub fn operator(name: impl Into<String>, operator: FilterOperator) -> Self {
        Self::new(name, Kind::Operator(operator, false))
    }

    /// Apply an application callback to the normalized value.
    ///
    /// Callback errors propagate unchanged from query execution. Clones share the callback.
    pub fn callback(
        name: impl Into<String>,
        callback: impl Fn(Builder<M>, &Value) -> Result<Builder<M>> + Send + Sync + 'static,
    ) -> Self {
        Self::new(name, Kind::Custom(Arc::new(callback)))
    }

    /// Map an exact or operator filter to a trusted SQL column name.
    ///
    /// Text filters use their typed column; callbacks own their column selection.
    pub fn internal_name(mut self, column: impl Into<String>) -> Self {
        self.internal = column.into();
        self
    }

    /// Parse string operands of exact and operator filters into the SQL binding type `T`.
    ///
    /// For example, use `.parse_strings_as::<i64>()` on an integer ID. Parsing
    /// applies to each list member after splitting and removing any operator prefix.
    pub fn parse_strings_as<T: FromStr + Into<db::Value<'static>>>(mut self) -> Self {
        if matches!(self.kind, Kind::Exact | Kind::Operator(_, _)) {
            self.parse_string = Some(|text| {
                text.parse::<T>()
                    .map(|parsed| db::expr(parsed.into()))
                    .map_err(|_| Error::InvalidFilterOperand(type_name::<T>()))
            });
        }
        self
    }

    /// Apply this value only when the filter is absent. Null enables nullability.
    pub fn default(mut self, value: impl Into<Value>) -> Self {
        let value = value.into();
        self.nullable |= value.is_null();
        self.default = Some(value);
        self
    }

    /// Remove a default without changing explicit request handling or nullability.
    pub fn unset_default(mut self) -> Self {
        self.default = None;
        self
    }

    /// Retain null values and convert empty strings to null.
    pub fn nullable(mut self) -> Self {
        self.nullable = true;
        self
    }

    /// Accumulate values to remove recursively before applying this filter.
    pub fn ignore(mut self, values: impl IntoIterator<Item = Value>) -> Self {
        value::extend_ignored(&mut self.ignored, values);
        self
    }

    /// Override list splitting for this filter; an empty separator disables it.
    pub fn delimiter(mut self, delimiter: impl Into<String>) -> Self {
        self.delimiter = Some(delimiter.into());
        self
    }

    /// Combine operator list members with OR. Other filter types are unchanged.
    pub fn or_values(mut self) -> Self {
        if let Kind::Operator(_, any) = &mut self.kind {
            *any = true;
        }
        self
    }

    pub(crate) fn apply(
        &self,
        query: Builder<M>,
        requested: Option<&Value>,
        config: &Config,
    ) -> Result<Builder<M>> {
        let value = match (requested, &self.default) {
            (Some(value), _) if self.parse_string.is_none() => {
                crate::request::booleans(value.clone())
            }
            (Some(value), _) | (None, Some(value)) => value.clone(),
            (None, None) => return Ok(query),
        };
        let delimiter =
            self.delimiter
                .as_deref()
                .unwrap_or(if config.filter_value_splitting_enabled {
                    &config.delimiter
                } else {
                    ""
                });
        let Some(value) = value::resolve(
            value,
            delimiter,
            &self.ignored,
            self.nullable,
            self.parse_string.is_some(),
        ) else {
            return Ok(query);
        };
        if let Kind::Custom(callback) = &self.kind {
            return callback(query, &value);
        }
        let is_list = value.is_array();
        let mut values = match value {
            Value::Array(values) => values,
            value => vec![value],
        };
        if is_list && matches!(self.kind, Kind::Text(_)) {
            values.retain(|value| scalar(value).is_some_and(|text| !text.is_empty()));
        }
        if values.is_empty() {
            return Ok(query);
        }
        let mut conditions = vec![];
        for value in values {
            conditions.push(match &self.kind {
                Kind::Exact => col(&self.internal).eq(value::expression(value, self.parse_string)?),
                Kind::Text(condition) => {
                    let text = scalar(&value).ok_or(Error::ExpectedText)?;
                    condition(&text)
                }
                Kind::Operator(operator, _) => {
                    operator.condition(&self.internal, value, self.parse_string)?
                }
                Kind::Custom(_) => unreachable!(),
            });
        }
        Ok(
            query.filter(if matches!(self.kind, Kind::Operator(_, false)) {
                db::all(conditions)
            } else {
                db::any(conditions)
            }),
        )
    }
}
