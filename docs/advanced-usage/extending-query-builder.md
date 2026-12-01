---
title: Extending query builder
weight: 1
---

- Pass an existing native query into `QueryBuilder::new`.
- Existing constraints, joins, named connections, limits and eager loads remain on it.
- Requested or default sorting replaces existing ordering.

```rust
# use spatie_query_builder::*;
# mod fixture { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/mod.rs")); }
# use fixture::User;
# tokio::runtime::Runtime::new().unwrap().block_on(async {
# fixture::app().scope(async || {
let query = QueryBuilder::new(
    User::query().filter(User::active.eq(true)),
    QueryBuilderRequest::default(),
).build()?;

let users = query.filter(User::score.gt(50)).get().await?;
# assert_eq!(users[0].id, 3);
# Ok::<(), Error>(())
# }).await.unwrap();
# });
```

- Filter, sort and include callbacks take ownership of a native builder and return `Result<Builder<M>>`.
- Propagate validation failures as typed package errors and database failures as `Error::Framework`. Laravel's native error retains its `chain`, status and downcasting methods.
- Do not reconstruct the subject from its table name, which would discard its connection and application constraints.

- Use `builder.clone()` to branch a configured query. Changing one branch's allowlists or settings does not change the original. Native subject clauses and eager loads are retained.
- Models do not need to implement `Clone`. Callback captures are shared, so application-owned mutable callback state remains shared.
- Calling `build`, `get`, `count`, `first` or `paginate` rebuilds from the original subject and invokes callbacks again. These operations do not consume the configured builder.

## Handling validation errors

Match the error variant instead of parsing its message:

```rust
use spatie_query_builder::{Error, QueryBuilderRequest};

let request = QueryBuilderRequest::from_query("filter[name");
assert!(matches!(request, Err(Error::UnclosedParameter)));
```

- `ExpectedRequestObject` rejects non-object JSON input.
- `MalformedParameter`, `UnclosedParameter`, `ParameterNestingTooDeep`, `InvalidArrayIndex` and `ArrayIndexTooLarge` describe URL parsing failures. Nesting is limited to 32 path components and array indexes to 10,000. Top-level keys such as `0` are parameter names. Numeric components inside brackets are array indexes.
- `NotAllowed` contains the category and sorted, deduplicated unknown and allowed names.
- `ExpectedScalar`, `ExpectedText`, `InvalidDynamicOperator` and `OrderedNullComparison` describe built-in filter failures.
- `InvalidPagination` rejects zero values and overflowing offsets.
- `Json` propagates callback JSON conversion errors. `Framework` retains the native Laravel error.
- `Error` is non-exhaustive, so include a fallback arm when matching it.

## Application-owned models

- `QueryBuilder<M>` preserves the model type supplied by the application, including native `#[model(table = "accounts", connection = "reporting")]` settings, relation declarations and hooks.
- Pass that model's query directly to `QueryBuilder::new`. No package model configuration key or replacement model registry is needed.
