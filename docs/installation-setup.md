---
title: Installation & setup
weight: 4
---

Install version 0.1.3 from crates.io.

```toml
[dependencies]
laravel = { package = "laravel-rust", version = ">=0.3.0, <1.0", default-features = false, features = ["database-sqlite"] }
spatie-laravel-query-builder = "0.1.3"
```

- Cargo downloads Laravel `>=0.3.0, <1.0` and Package Tools `>=0.1.10, <1.0` from crates.io.
- Configure the application's database connection and migrations normally.
- Execute queries inside a Laravel HTTP request, command or `Application::scope`.

Package settings are caller-owned. Pass `.config(config)` to each builder:

```rust
use spatie_query_builder::{Config, Parameters};

let config = Config {
    delimiter: "|".into(),
    parameters: Parameters { sort: "order".into(), ..Parameters::default() },
    ..Config::default()
};
# assert_eq!(config.parameters.sort, "order");
```

- Parameter names default to `filter`, `sort`, `include`, `fields`, and `append`, with a comma delimiter.
- Set `parameters.filter` to `None` to read top-level filter parameters.
- `filter_value_splitting_enabled` controls splitting for filters only.
- The three `disable_invalid_*_query_exception` flags ignore unknown filters, sorts or includes without granting access to them. Fields always require an exact allowlist.

## Typed application configuration

`service_provider()` returns `spatie_package_tools::Package<spatie_query_builder::Config>`. The package-owned marker keeps this provider distinct from other nested package providers.

Register the package-tools provider when multiple handlers share environment-backed settings:

```rust
use laravel::Application;
use spatie_query_builder::{Config, service_provider};

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .create();
# assert_eq!(app.config().section::<Config>().delimiter, ",");
```

- Read `laravel::config().section::<Config>().clone()` inside an application context and pass it to `.config(...)`. A handler can also take a native `laravel::config::Section<Config>` argument.
- Application `with_config` callbacks run after provider defaults and can replace or adjust the typed section.
- Query builders never read global configuration implicitly. The provider is optional when you pass settings directly.
- No installation command or generated configuration file is required.

`Config::from_env` reads these variables through Laravel's environment reader:

- `QUERY_BUILDER_DELIMITER` defaults to `,`.
- `QUERY_BUILDER_FILTER_PARAMETER`, `QUERY_BUILDER_SORT_PARAMETER`, `QUERY_BUILDER_INCLUDE_PARAMETER`, `QUERY_BUILDER_FIELDS_PARAMETER`, and `QUERY_BUILDER_APPEND_PARAMETER` default to the corresponding names above.
- `QUERY_BUILDER_FILTER_VALUE_SPLITTING_ENABLED` defaults to `true`.
- `QUERY_BUILDER_DISABLE_INVALID_FILTER_QUERY_EXCEPTION`, `QUERY_BUILDER_DISABLE_INVALID_SORT_QUERY_EXCEPTION`, and `QUERY_BUILDER_DISABLE_INVALID_INCLUDE_QUERY_EXCEPTION` default to `false`.
- `QUERY_BUILDER_CONVERT_FIELD_NAMES_TO_SNAKE_CASE` defaults to `false`.

Invalid boolean values in application configuration fail startup through Laravel's normal environment validation. Set `parameters.filter = None` in code when filters should use top-level parameters.

- The Cargo package name is `spatie-laravel-query-builder`; Rust imports use `spatie_query_builder`.
- The package enables the framework's database API without selecting a driver. Enable `database-sqlite`, `database-mysql`, or `database-postgres` on the application's Laravel dependency.
