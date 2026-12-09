---
title: Requirements
weight: 3
---

- Rust 1.99 or newer, edition 2024, and `laravel-rust` >=0.1.0, <1.0.
- Package-tools 0.1.8 requires Laravel Rust 0.3 or newer in the resolved application.
- Select a database driver through Laravel's features.
- A C compiler when selecting bundled SQLite.
- Database work runs asynchronously inside Laravel's application context.
- Tests execute against SQLite. Other database drivers are not tested by this package.
- Install version 0.1.0 from crates.io.
