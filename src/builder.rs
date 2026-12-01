use crate::{
    AllowedFilter, AllowedInclude, AllowedSort, Builder, Config, Error, QueryBuilderRequest,
    Result, sort::DefaultSort,
};
use laravel::{model::Model, pagination::Paginator};
use std::{collections::BTreeSet, fmt};

type Projection<M> = fn(Builder<M>, Vec<String>) -> Builder<M>;

/// Applies request allowlists to a native Laravel query, retaining its connection and clauses.
#[must_use]
pub struct QueryBuilder<M = ()> {
    subject: Builder<M>,
    request: QueryBuilderRequest,
    config: Config,
    filters: Vec<AllowedFilter<M>>,
    sorts: Vec<AllowedSort<M>>,
    default_sorts: Vec<DefaultSort<M>>,
    includes: Vec<AllowedInclude<M>>,
    fields: Vec<String>,
    projection: Option<Projection<M>>,
}

impl<M> fmt::Debug for QueryBuilder<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryBuilder")
            .field("config", &self.config)
            .field("filters", &self.filters)
            .field("sorts", &self.sorts)
            .field("includes", &self.includes)
            .field("fields", &self.fields)
            .finish_non_exhaustive()
    }
}

impl<M> Clone for QueryBuilder<M> {
    fn clone(&self) -> Self {
        Self {
            subject: self.subject.clone(),
            request: self.request.clone(),
            config: self.config.clone(),
            filters: self.filters.clone(),
            sorts: self.sorts.clone(),
            default_sorts: self.default_sorts.clone(),
            includes: self.includes.clone(),
            fields: self.fields.clone(),
            projection: self.projection,
        }
    }
}

impl<M: 'static> QueryBuilder<M> {
    /// Configure a native query using explicit request data and default settings.
    pub fn new(subject: Builder<M>, request: QueryBuilderRequest) -> Self {
        Self {
            subject,
            request,
            config: Config::default(),
            filters: vec![],
            sorts: vec![],
            default_sorts: vec![],
            includes: vec![],
            fields: vec![],
            projection: None,
        }
    }

    /// Replace the caller-owned request settings.
    pub fn config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Replace the filter allowlist. Independent filters combine with AND.
    pub fn allowed_filters(
        mut self,
        filters: impl IntoIterator<Item = impl Into<AllowedFilter<M>>>,
    ) -> Self {
        self.filters = filters.into_iter().map(Into::into).collect();
        self
    }

    /// Replace the sort allowlist. Request order determines sort precedence.
    pub fn allowed_sorts(
        mut self,
        sorts: impl IntoIterator<Item = impl Into<AllowedSort<M>>>,
    ) -> Self {
        self.sorts = sorts.into_iter().map(Into::into).collect();
        self
    }

    /// Defaults use the same allowlisted names (and callbacks) as requested sorts.
    pub fn default_sort(mut self, sort: impl Into<String>) -> Self {
        self.default_sorts.push(DefaultSort::Allowed(sort.into()));
        self
    }

    /// Install an application-owned default without exposing it to request sorting.
    pub fn default_sort_with(mut self, sort: AllowedSort<M>) -> Self {
        self.default_sorts.push(DefaultSort::Custom(sort));
        self
    }

    /// Replace the include allowlist. Only exactly matching names invoke callbacks.
    pub fn allowed_includes(
        mut self,
        includes: impl IntoIterator<Item = AllowedInclude<M>>,
    ) -> Self {
        self.includes = includes.into_iter().collect();
        self
    }

    /// Validate all request names before invoking any application callbacks.
    ///
    /// Returns a native query without executing it. Repeated calls rebuild from
    /// the original subject and invoke callbacks again.
    ///
    /// # Errors
    /// Returns errors for unknown names, invalid filter values or failed callbacks.
    pub fn build(&self) -> Result<Builder<M>> {
        let filters = self.request.filters(&self.config);
        let requested_sorts = self.request.sorts(&self.config);
        let includes = self.request.includes(&self.config);
        let fields = self.request.fields(&self.config);
        validate(
            "filters",
            filters.keys().map(String::as_str),
            self.filters.iter().map(|f| f.name.as_str()),
            self.config.disable_invalid_filter_query_exception,
        )?;
        let sorts = self.resolve_sorts(&requested_sorts)?;
        validate(
            "includes",
            includes.iter().map(String::as_str),
            self.includes.iter().map(|i| i.name.as_str()),
            self.config.disable_invalid_include_query_exception,
        )?;
        if fields.values().flatten().all(String::is_empty)
            && self
                .request
                .data()
                .contains_key(&self.config.parameters.fields)
        {
            return Err(Error::EmptyFieldSelection);
        }
        let fields: Vec<String> = fields
            .into_iter()
            .flat_map(|(table, fields)| {
                fields.into_iter().map(move |field| {
                    if table == "_" {
                        field
                    } else {
                        format!("{table}.{field}")
                    }
                })
            })
            .collect();
        validate(
            "fields",
            fields.iter().map(String::as_str),
            self.fields.iter().map(String::as_str),
            false,
        )?;

        let mut query = self.subject.clone();
        for filter in &self.filters {
            if let Some(value) = filters.get(&filter.name).or(filter.default.as_ref()) {
                query = filter.apply(query, value, &self.config)?;
            }
        }
        if !sorts.is_empty() {
            query = query.unordered();
        }
        for (sort, descending) in sorts {
            query = sort.apply(query, descending)?;
        }
        for name in includes {
            if let Some(include) = self.includes.iter().find(|include| include.name == name) {
                query = (include.apply)(query)?;
            }
        }
        if !fields.is_empty()
            && let Some(project) = self.projection
        {
            query = project(query, fields);
        }
        Ok(query)
    }

    fn resolve_sorts<'a>(
        &'a self,
        requested: &[String],
    ) -> Result<Vec<(&'a AllowedSort<M>, bool)>> {
        let names: Vec<_> = if requested.is_empty() {
            self.default_sorts
                .iter()
                .filter_map(|sort| match sort {
                    DefaultSort::Allowed(name) => Some(name.as_str()),
                    DefaultSort::Custom(_) => None,
                })
                .collect()
        } else {
            requested.iter().map(String::as_str).collect()
        };
        validate(
            "sorts",
            names.iter().map(|name| name.trim_start_matches('-')),
            self.sorts.iter().map(|sort| sort.name.as_str()),
            self.config.disable_invalid_sort_query_exception,
        )?;
        let find = |name: &str| {
            self.sorts
                .iter()
                .find(|sort| sort.name == name.trim_start_matches('-'))
                .map(|sort| (sort, name.starts_with('-')))
        };
        Ok(if requested.is_empty() {
            self.default_sorts
                .iter()
                .filter_map(|sort| match sort {
                    DefaultSort::Allowed(name) => find(name),
                    DefaultSort::Custom(sort) => Some((sort, sort.descending)),
                })
                .collect()
        } else {
            names.into_iter().filter_map(find).collect()
        })
    }

    /// Count rows after applying the request.
    ///
    /// # Errors
    /// Returns validation, callback or database errors.
    pub async fn count(&self) -> Result<u64> {
        Ok(self.build()?.count().await?)
    }
}

impl<M: Model> QueryBuilder<M> {
    /// Fetch all matching models with their requested relationships.
    ///
    /// # Errors
    /// Returns validation, callback or database errors.
    pub async fn get(&self) -> Result<Vec<M>> {
        Ok(self.build()?.get().await?)
    }

    /// Fetch the first matching model, or `None` when no rows match.
    ///
    /// # Errors
    /// Returns validation, callback or database errors.
    pub async fn first(&self) -> Result<Option<M>> {
        Ok(self.build()?.first().await?)
    }

    /// Fetch a one-based page and its total count using Laravel's paginator.
    ///
    /// # Errors
    /// Returns [`Error::InvalidPagination`] for zero values or an overflowing
    /// offset, or propagates validation, callback and database errors.
    pub async fn paginate(&self, per_page: u64, page: u64) -> Result<Paginator<M>> {
        check_page(per_page, page)?;
        Ok(self.build()?.paginate(per_page).page(page).await?)
    }
}

impl QueryBuilder {
    /// Laravel deliberately permits projection only for table queries, not model queries.
    ///
    /// Replace the field allowlist. With no requested fields the native projection
    /// stays unchanged; this method does not redact results on its own.
    pub fn allowed_fields(mut self, fields: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.fields = fields.into_iter().map(Into::into).collect();
        self.projection = Some(|query, fields| query.select(fields));
        self
    }
}

fn check_page(per_page: u64, page: u64) -> Result<()> {
    if per_page == 0 || page == 0 || (page - 1).checked_mul(per_page).is_none() {
        return Err(Error::InvalidPagination);
    }
    Ok(())
}

fn validate<'a>(
    kind: &'static str,
    requested: impl IntoIterator<Item = &'a str>,
    allowed: impl IntoIterator<Item = &'a str>,
    disabled: bool,
) -> Result<()> {
    if disabled {
        return Ok(());
    }
    let allowed: BTreeSet<_> = allowed.into_iter().collect();
    let unknown: BTreeSet<_> = requested
        .into_iter()
        .filter(|name| !allowed.contains(name))
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    Err(Error::NotAllowed {
        kind,
        unknown: unknown.into_iter().map(str::to_owned).collect(),
        allowed: allowed.into_iter().map(str::to_owned).collect(),
    })
}
