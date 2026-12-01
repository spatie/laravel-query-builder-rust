---
title: Filtering
weight: 1
---

- Register filters with `allowed_filters`.
- Unknown names return `Error::NotAllowed` before application callbacks run.
- Different filters combine with AND.

```rust
# use spatie_query_builder::*;
# mod fixture { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/mod.rs")); }
# use fixture::User;
# tokio::runtime::Runtime::new().unwrap().block_on(async {
# fixture::app().scope(async || {
let request = QueryBuilderRequest::from_query("filter[name]=John&filter[score]=>=40,<90")?;
let users = QueryBuilder::new(User::query(), request)
    .allowed_filters([
        AllowedFilter::partial("name", User::name),
        AllowedFilter::operator("score", FilterOperator::Dynamic).parse_strings_as::<i64>(),
    ])
    .get().await?;
# assert_eq!(users[0].id, 1);
# assert_eq!(users.len(), 1);
# Ok::<(), Error>(())
# }).await.unwrap();
# });
```

## Filter types

- `partial(name, column)`, `begins_with(name, column)` and `ends_with(name, column)` take a native `Column<Model, String>`. Laravel's `contains`, `starts_with` and `ends_with` supply literal `%`, `_` and backslash handling. Case sensitivity follows Laravel's database behavior; SQLite ignores ASCII case only.
- `exact(name)` uses equality for scalar values and OR for lists. `.internal_name("users.name")` maps the public exact/operator name to a native SQL column. Text filters already name their typed column, so no internal-name override is needed for them.
- For numeric URL filters, declare the binding type, for example `AllowedFilter::exact("id").parse_strings_as::<i64>()`. PostgreSQL requires this for comparisons against numeric columns. Use it on numeric JSON paths in SQLite as well. Each string operand must parse as the declared type or the builder returns `Error::InvalidFilterOperand`. The default preserves strings such as product codes with leading zeros.
- `operator(name, operator)` accepts `Equal`, `NotEqual`, `LessThan`, `GreaterThan`, `LessThanOrEqual`, `GreaterThanOrEqual`, or `Dynamic`. Dynamic strings recognize `<=`, `>=`, `<>`, `<`, `>`, `=`. Operator lists combine with AND; `.or_values()` uses OR. Ordered null comparisons are errors.

- `.default(value)` applies only when the filter is absent. `.unset_default()` removes it without changing explicit request handling or nullability.
- `.ignore(values)` accumulates ignored values across calls and removes them recursively from lists and objects.
- Values use JSON equality after normalizing `"true"` and `"false"` into booleans. Other scalar types are not coerced.
- Callbacks retain nested objects, object keys and list shape, even if only one list item survives. Entirely ignored or empty collections apply no filter.

- `.nullable()` converts empty strings into null values; otherwise explicit null values are ignored. `.default(null)` also enables nullable behavior.
- Exact and equality/inequality operator filters turn null values into SQL null comparisons. Ordered null comparisons return `Error::OrderedNullComparison`.
- Text filters require non-null scalar values; use a callback for nullable text behavior. Text lists skip empty and malformed members rather than broadening the search.
- Filter lists split on commas unless configuration or `.delimiter(...)` changes it. Boolean strings are normalized after splitting too, so `filter[active]=true,false` matches either boolean value.

## Custom filters, scopes and groups

- Callbacks receive a native builder and the normalized JSON value, returning `Result<Builder<Model>>`.
- Parse and validate application-specific values in the callback. JSON conversion errors propagate through `Error::Json` using `?`.
- Compose native conditions using `&` and `|`. An application scope can be an ordinary function that accepts and returns the native builder.

For example, a callback can use `query.has_where(User::posts, Post::title.eq(title))` for a related title, or `query.filter(User::name.contains(text) | User::nickname.contains(text))` for an OR group. Related names are explicitly registered; dotted strings never automatically resolve model methods. See [relationships](including-relationships.md).

Laravel 0.1.0 has no ORM soft deletes. There is no built-in `trashed` filter or automatic deleted-row exclusion.
