---
title: Multi value delimiter
weight: 4
---

- List values split on commas by default.
- Set `Config::delimiter` for filters, sorts, includes and fields, or `.delimiter(...)` on one filter to override only that filter.

```rust
use spatie_query_builder::Config;

let config = Config { delimiter: "|".into(), ..Config::default() };
# assert_eq!(config.delimiter, "|");
```

- `filter[name]=John|Jane` then supplies two filter values, while literal commas remain part of each value.
- Use an empty delimiter to disable splitting, or set `filter_value_splitting_enabled` to `false` to disable it for filters only.
- Explicit request arrays are still lists. In URL lists, numeric indexes determine order and missing indexes contribute no values. For example, `filter[nickname][1]=JJ` supplies just `JJ`, including for nullable filters.
- Encode literal `+` as `%2B` in URL query strings.
