/// Validation and execution failures returned by query operations.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Request names that are not exposed by the application.
    #[error("invalid {kind}: {unknown:?}; allowed: {allowed:?}")]
    NotAllowed {
        /// The rejected category: filters, sorts, includes or fields.
        kind: &'static str,
        /// Unknown names, sorted and deduplicated.
        unknown: Vec<String>,
        /// Allowed names, sorted and deduplicated.
        allowed: Vec<String>,
    },
    /// Explicit request data was not a JSON object.
    #[error("request data must be an object")]
    ExpectedRequestObject,
    /// Text followed a closing bracket without opening another bracket.
    #[error("malformed bracket parameter")]
    MalformedParameter,
    /// A parameter contained an opening bracket without a closing bracket.
    #[error("unclosed bracket parameter")]
    UnclosedParameter,
    /// A query parameter exceeded the maximum of 32 path components.
    #[error("parameter nesting exceeds 32")]
    ParameterNestingTooDeep,
    /// A numeric array index could not be represented as a platform index.
    #[error("invalid array index")]
    InvalidArrayIndex,
    /// An array index exceeded the maximum of 10,000.
    #[error("parameter array index exceeds 10000")]
    ArrayIndexTooLarge,
    /// The request supplied a sparse field selection without any usable field names.
    #[error("the fields parameter must contain at least one field name")]
    EmptyFieldSelection,
    /// Page sizes or numbers were zero, or their offset overflowed.
    #[error("page and per_page must be positive and their offset must fit u64")]
    InvalidPagination,
    /// A built-in filter received an object or a nested list.
    #[error("expected a scalar filter value")]
    ExpectedScalar,
    /// A text filter received a value that cannot be converted to text.
    #[error("expected a non-null scalar text filter value")]
    ExpectedText,
    /// A dynamic operator received neither a string nor null.
    #[error("dynamic operators require a string or null")]
    InvalidDynamicOperator,
    /// A null value was compared with an ordered operator.
    #[error("null only supports equality operators")]
    OrderedNullComparison,
    /// A native Laravel query failed.
    #[error("{0}")]
    Framework(laravel::Error),
    /// Application callback JSON conversion failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Framework(error)
    }
}
