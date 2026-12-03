use crate::{Config, Error, Result};
use laravel::str::Str;
use serde_json::{Map, Value};
use std::{borrow::Cow, collections::BTreeMap};

/// Explicit request data: works with query strings or already-parsed HTTP bodies.
#[derive(Debug, Clone, Default)]
pub struct QueryBuilderRequest {
    data: Map<String, Value>,
}

impl QueryBuilderRequest {
    /// Read query parameters from a real Laravel request; body input is not merged.
    ///
    /// # Errors
    /// Returns the same parsing errors as [`Self::from_query`].
    pub fn from_request(request: &laravel::http::Request) -> Result<Self> {
        Self::from_query(request.uri().query().unwrap_or_default())
    }

    /// Use an explicit JSON object as request data.
    ///
    /// # Errors
    /// Returns [`Error::ExpectedRequestObject`] for non-object input.
    pub fn new(data: Value) -> Result<Self> {
        match data {
            Value::Object(data) => Ok(Self { data }),
            _ => Err(Error::ExpectedRequestObject),
        }
    }

    /// Parse URL-encoded parameters, including bracketed objects and arrays.
    ///
    /// A leading `?` is optional. Duplicate keys keep the last value. Parameters
    /// may have at most 32 path components and array indexes up to 10,000.
    /// Explicit array indexes determine order. Omitted positions add no values.
    ///
    /// # Errors
    /// Returns an error for malformed brackets, excessive nesting or invalid array indexes.
    pub fn from_query(query: &str) -> Result<Self> {
        let mut value = Value::Object(Map::new());
        for (key, item) in form_urlencoded::parse(query.trim_start_matches('?').as_bytes()) {
            let mut parts = vec![];
            let mut rest = key.as_ref();
            if let Some(index) = rest.find('[') {
                parts.push(&rest[..index]);
                rest = &rest[index..];
            } else {
                parts.push(rest);
                rest = "";
            }
            while !rest.is_empty() {
                let Some(tail) = rest.strip_prefix('[') else {
                    return Err(Error::MalformedParameter);
                };
                let Some(index) = tail.find(']') else {
                    return Err(Error::UnclosedParameter);
                };
                parts.push(&tail[..index]);
                rest = &tail[index + 1..];
                if parts.len() > 32 {
                    return Err(Error::ParameterNestingTooDeep);
                }
            }
            // The query root is always a map of parameter names. Numeric indexes
            // and append syntax apply only to components inside brackets.
            insert(
                &mut value[parts[0]],
                &parts[1..],
                Value::String(item.into_owned()),
            )?;
        }
        // URL values are strings. Any nulls here are slots reserved by insert()
        // for indexes that might still arrive later in the query string.
        remove_index_gaps(&mut value);
        Self::new(value)
    }

    /// Borrow the original data without filter normalization or list splitting.
    pub fn data(&self) -> &Map<String, Value> {
        &self.data
    }

    /// Read filters, recursively converting `"true"` and `"false"` to booleans.
    pub fn filters(&self, config: &Config) -> Map<String, Value> {
        self.raw_filters(config)
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.clone(), booleans(value.clone())))
            .collect()
    }

    pub(crate) fn raw_filters(&self, config: &Config) -> Option<&Map<String, Value>> {
        match &config.parameters.filter {
            Some(name) => self.data.get(name)?.as_object(),
            None => Some(&self.data),
        }
    }

    /// Read sort names in request order, retaining descending `-` prefixes.
    pub fn sorts(&self, config: &Config) -> Vec<String> {
        self.parts(&config.parameters.sort, config)
    }

    /// Read include names using the configured delimiter.
    pub fn includes(&self, config: &Config) -> Vec<String> {
        self.parts(&config.parameters.include, config)
    }

    /// Read append names for application-owned response serialization.
    ///
    /// Query builders do not apply these names to database queries.
    pub fn appends(&self, config: &Config) -> Vec<String> {
        self.parts(&config.parameters.append, config)
    }

    fn parts(&self, name: &str, config: &Config) -> Vec<String> {
        parts(
            self.data.get(name).unwrap_or(&Value::Null),
            &config.delimiter,
        )
        .into_iter()
        .filter(|value| !value.is_empty() && value != "0")
        .collect()
    }

    /// Read fields grouped by table; `_` contains unqualified field names.
    pub fn fields(&self, config: &Config) -> BTreeMap<String, Vec<String>> {
        let mut fields = BTreeMap::<String, Vec<String>>::new();
        let Some(value) = self.data.get(&config.parameters.fields) else {
            return fields;
        };
        if let Value::Object(tables) = value {
            for (table, value) in tables {
                for field in parts(value, &config.delimiter) {
                    fields
                        .entry(table.clone())
                        .or_default()
                        .push(field_name(&field, config));
                }
            }
            return fields;
        }
        let entries = match value {
            Value::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        for entry in entries {
            if entry.is_array() || entry.is_object() {
                continue;
            }
            for field in parts(entry, &config.delimiter) {
                let (table, name) = field.rsplit_once('.').unwrap_or(("_", &field));
                fields
                    .entry(table.into())
                    .or_default()
                    .push(field_name(name, config));
            }
        }
        fields
    }
}

fn field_name(field: &str, config: &Config) -> String {
    let field = field.rsplit('.').next().unwrap_or(field);
    if config.convert_field_names_to_snake_case {
        field.snake()
    } else {
        field.into()
    }
}

fn insert(target: &mut Value, parts: &[&str], value: Value) -> Result<()> {
    if parts.is_empty() {
        *target = value;
        return Ok(());
    }
    let part = parts[0];
    if part.is_empty() || part.bytes().all(|byte| byte.is_ascii_digit()) {
        let Value::Array(items) = target else {
            *target = Value::Array(vec![]);
            return insert(target, parts, value);
        };
        let index = if part.is_empty() {
            items.len()
        } else {
            part.parse::<usize>()
                .map_err(|_| Error::InvalidArrayIndex)?
        };
        if index > 10_000 {
            return Err(Error::ArrayIndexTooLarge);
        }
        items.resize(items.len().max(index + 1), Value::Null);
        return insert(&mut items[index], &parts[1..], value);
    }
    let Value::Object(object) = target else {
        *target = Value::Object(Map::new());
        return insert(target, parts, value);
    };
    insert(
        object.entry(part).or_insert(Value::Null),
        &parts[1..],
        value,
    )
}

fn remove_index_gaps(value: &mut Value) {
    match value {
        Value::Array(items) => {
            items.retain(|item| !item.is_null());
            items.iter_mut().for_each(remove_index_gaps);
        }
        Value::Object(entries) => entries.values_mut().for_each(remove_index_gaps),
        _ => {}
    }
}

pub(crate) fn scalar(value: &Value) -> Option<Cow<'_, str>> {
    match value {
        Value::String(value) => Some(Cow::Borrowed(value)),
        Value::Bool(value) => Some(if *value { "1" } else { "" }.into()),
        Value::Number(value) => Some(Cow::Owned(value.to_string())),
        _ => None,
    }
}

fn parts(value: &Value, delimiter: &str) -> Vec<String> {
    if let Value::Array(values) = value {
        return values
            .iter()
            .filter_map(scalar)
            .map(Cow::into_owned)
            .collect();
    }
    let Some(value) = scalar(value).filter(|value| !value.is_empty()) else {
        return vec![];
    };
    if delimiter.is_empty() {
        vec![value.into_owned()]
    } else {
        value.split(delimiter).map(str::to_owned).collect()
    }
}

pub(crate) fn booleans(value: Value) -> Value {
    match value {
        Value::String(ref text) if text == "true" => Value::Bool(true),
        Value::String(ref text) if text == "false" => Value::Bool(false),
        Value::Array(values) => Value::Array(values.into_iter().map(booleans).collect()),
        Value::Object(values) => Value::Object(
            values
                .into_iter()
                .map(|(key, value)| (key, booleans(value)))
                .collect(),
        ),
        value => value,
    }
}
