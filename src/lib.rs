#![doc = include_str!("../README.md")]

mod builder;
mod config;
mod error;
mod filter;
mod include;
mod request;
mod sort;

pub use builder::QueryBuilder;
pub use config::{Config, Parameters};
pub use error::Error;
pub use filter::{AllowedFilter, FilterOperator};
pub use include::AllowedInclude;
pub use laravel::db::{Builder, col};
pub use request::QueryBuilderRequest;
pub use serde_json::{Value, json};
pub use sort::AllowedSort;

/// A query operation that can fail validation or database execution.
pub type Result<T> = std::result::Result<T, Error>;

/// Register environment-backed configuration defaults with Laravel.
///
/// Add this provider with `Application::configure().with_providers(...)`.
/// Application configuration runs afterward and can override these defaults.
/// Queries still receive their configuration explicitly through [`QueryBuilder::config`].
pub fn service_provider() -> spatie_package_tools::Package<Config> {
    spatie_package_tools::Package::<Config>::new("query-builder").config(|config, env| {
        config.set(Config::from_env(env));
    })
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
