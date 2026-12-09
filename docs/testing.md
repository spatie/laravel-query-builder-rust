---
title: Testing
weight: 99
---

Run from the package directory:

```sh
./scripts/check
rustup toolchain install 1.99.0 --profile minimal
cargo +1.99.0 test --locked --all-targets
cargo +1.99.0 test --locked --doc
```

- `check` validates guide links, formatting, strict Clippy, integration tests, executable guide examples and API docs. Compiler and rustdoc warnings are errors.
- Clippy checks unnecessary clones and collections, error documentation and Markdown identifiers in addition to its default lints. Public items require documentation and `Debug` implementations.
- `build.rs` discovers every Markdown guide recursively, so new guide examples join the doctest suite automatically. The README is also included in rustdoc.
- `tests/common/mod.rs` boots a Laravel application with `refresh_database`, native model creation through `create!` and migrations from `tests/migrations`.
- Each application uses an isolated in-memory SQLite database. HTTP tests use Laravel's request dispatcher, router and middleware without opening a socket. No database adapter or framework fake is used.

The fixture uses the package's current directory (`for_testing("./")`) as its application base. Keep the trailing forward slash: Laravel 0.1.0 rebases SQLx's generated in-memory filename against this base, and Windows drive prefixes or backslash separators make SQLx 0.9.1 panic while serializing its connection URL. The relative forward-slash base avoids that upstream issue without replacing SQLite, skipping Windows tests or patching the framework.

- Query tests cover URL/body isolation, allowlists, literal wildcard and SQL-shaped input, bound filter values, aliases, custom callbacks and native subject constraints.
- Filter tests compare fixed and dynamic operators on both sides of a boundary, assert typed validation errors and exercise recursive ignored values and grouped conditions.
- Relationship tests load nested and per-parent constrained relations, belongs-to models and aggregates. Retrieval tests cover sparse table results and native pagination.
- Request property tests check URL encoding round trips. Boundary tests assert nesting and array limits, including the largest accepted values.

- Configuration tests register the package-tools provider, check environment-backed settings and application overrides, and reject malformed boolean environment values at startup.
- Other public API tests cover independent query clones, trusted default sorting, field conversion and a caller-defined model with a custom table and named connection.

- CI runs the checks on stable Rust for Linux, macOS and Windows, plus Rust 1.99 on Linux. No crates.io publish step runs.
- For a standalone docs build, select a native database driver explicitly:

```sh
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --features laravel/database-sqlite
```

Dependency checks require `cargo-audit` and `cargo-machete`:

```sh
cargo install cargo-audit cargo-machete --locked
./scripts/check-dependencies
```

The audit reads the committed lockfile and RustSec advisory database. It does not patch or suppress upstream framework advisories.
