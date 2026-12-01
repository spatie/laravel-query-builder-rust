---
title: Selecting fields
weight: 4
---

- Laravel model queries require every model column and have no `select` method.
- Use a native table query and a `FromRow` result for sparse SQL projections:

```rust
use laravel::db;
# use spatie_query_builder::*;
# mod fixture { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/mod.rs")); }
# tokio::runtime::Runtime::new().unwrap().block_on(async {
# fixture::app().scope(async || {
let request = QueryBuilderRequest::from_query("fields[users]=id,name&sort=id")?;
let users: Vec<(i64, String)> = QueryBuilder::new(db::table("users"), request)
    .allowed_fields(["users.id", "users.name"])
    .allowed_sorts(["id"])
    .build()?.get().await?;
# assert_eq!(users[0], (1, "John".into()));
# Ok::<(), Error>(())
# }).await.unwrap();
# });
```

- `fields[users]=id,name` requires the exact allowlist `users.id`, `users.name`.
- Unqualified `fields=id,name` requires `id`, `name`.
- The `FromRow` type must match the requested projection and order. For variable field sets, use an application response mapping.
- An explicitly supplied field selection must contain at least one usable name. Empty lists and malformed selections such as `fields[users][id]=1` return `Error::EmptyFieldSelection` before callbacks run.
- `allowed_fields` alone does not redact the subject's default projection when the request omits `fields`.

- Sparse included model fields are not supported. Map fully loaded models into an application response type to reduce JSON output rather than SQL columns.

- Set `Config::convert_field_names_to_snake_case` to accept `fields[posts]=userId` for the native column `user_id`.
- Conversion happens before allowlist validation. Register `posts.user_id`, not `posts.userId`. Table names stay unchanged.
