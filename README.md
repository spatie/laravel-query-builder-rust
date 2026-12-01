# Build database queries from API requests

Apply allowed request filters, sorts and includes to your model queries. Keep application constraints, relationship loading and pagination without exposing arbitrary query methods to request input.

Given a `User` model, handle `/users?filter[name]=John&sort=-score&include=posts`:

```rust
use spatie_query_builder::{AllowedFilter, AllowedInclude, QueryBuilder, QueryBuilderRequest};
# mod fixture { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/mod.rs")); }
# use fixture::User;
# tokio::runtime::Runtime::new().unwrap().block_on(async {
# fixture::app().scope(async || {
# let request = QueryBuilderRequest::from_query("filter[name]=John&sort=-score&include=posts").unwrap();

let users = QueryBuilder::new(User::query(), request)
    .allowed_filters([AllowedFilter::partial("name", User::name)])
    .allowed_sorts(["score"])
    .allowed_includes([
        AllowedInclude::callback("posts", |query| Ok(query.with(User::posts))),
    ])
    .get()
    .await?;
# assert_eq!(users.iter().map(|user| user.id).collect::<Vec<_>>(), [3, 1]);
# assert_eq!(users[1].posts.len(), 2);
# Ok::<(), spatie_query_builder::Error>(())
# }).await.unwrap();
# });
```

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-query-builder-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-query-builder-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

All documentation is available [on our documentation site](https://spatie.be/docs/laravel-query-builder-rust/v1/introduction).

You can install the package with Cargo:

```sh
cargo add spatie-laravel-query-builder
```

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [Original package contributors](https://github.com/spatie/laravel-query-builder/graphs/contributors)
- [All Contributors](https://github.com/spatie/laravel-query-builder-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
