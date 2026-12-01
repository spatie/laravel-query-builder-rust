//! Query allowlists, native retrieval and HTTP request handling.

mod common;
use common::*;
use laravel::{db, testing::MakesHttpRequests};
use spatie_query_builder::*;

#[laravel::test(app = common::app)]
async fn cloned_builders_branch_independently_and_keep_callbacks_and_native_eager_loads() {
    let original = QueryBuilder::new(
        User::query()
            .filter(User::active.eq(true))
            .with(User::posts),
        QueryBuilderRequest::from_query("filter[name]=John&include=stats").unwrap(),
    )
    .allowed_filters([AllowedFilter::partial("name", User::name)])
    .allowed_sorts(["id"])
    .default_sort_with(AllowedSort::callback("rank", |query, _| {
        Ok(query.order_by(User::score.desc()))
    }))
    .default_sort("id")
    .allowed_includes([AllowedInclude::callback("stats", |query| {
        Ok(query.with_count(User::posts))
    })]);
    let branch = original
        .clone()
        .allowed_filters([AllowedFilter::exact("name")]);
    let users = branch.get().await.unwrap();
    assert_eq!(ids(&users), [1]);
    assert_eq!(users[0].posts.len(), 2);
    assert_eq!(users[0].posts.count(), 2);
    let users = original.get().await.unwrap();
    assert_eq!(ids(&users), [3, 1]);
    assert_eq!(users[0].posts.len(), 1);
    assert_eq!(users[0].posts.count(), 1);
}

#[tokio::test]
async fn http_requests_filter_sort_and_include_real_models() {
    let app = app();
    app.get("/users?filter[name]=john&filter[active]=true&sort=-score&include=posts")
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json_path("0.id", 3)
        .assert_json_path("1.id", 1)
        .assert_json_path("1.posts.0.title", "Rust");
    app.post("/users?filter[name]=Jane")
        .json(json!({"filter":{"name":"John"}}))
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.id", 2);
}

#[tokio::test]
async fn requests_reject_unknown_names_without_running_extensions() {
    let app = app();
    for query in [
        "filter[password]=x",
        "sort=password",
        "include=secrets",
        "fields[users]=password",
    ] {
        app.get(format!("/users?{query}")).await.assert_status(400);
    }
    app.scope(async || {
        let result = query("filter[name]=John&sort=secret")
            .allowed_filters([AllowedFilter::callback("name", |_, _| {
                panic!("must validate first")
            })])
            .get()
            .await;
        assert!(matches!(
            result,
            Err(Error::NotAllowed { kind: "sorts", .. })
        ));
    })
    .await;
}

#[tokio::test]
async fn partial_prefix_suffix_and_exact_filters_bind_literal_values() {
    app()
        .scope(async || {
            for (request, filter, expected) in [
                (
                    "filter[name]=JOHN",
                    AllowedFilter::partial("name", User::name),
                    vec![1, 3],
                ),
                (
                    "filter[name]=Jo",
                    AllowedFilter::begins_with("name", User::name),
                    vec![1],
                ),
                (
                    "filter[name]=John",
                    AllowedFilter::ends_with("name", User::name),
                    vec![1, 3],
                ),
                (
                    "filter[name]=John,Jane",
                    AllowedFilter::exact("name"),
                    vec![1, 2],
                ),
                (
                    "filter[name]=100%25_%5C",
                    AllowedFilter::partial("name", User::name),
                    vec![4],
                ),
                (
                    "filter[name]=%27%20OR%201%3D1--",
                    AllowedFilter::partial("name", User::name),
                    vec![],
                ),
            ] {
                let users = query(request)
                    .allowed_filters([filter])
                    .allowed_sorts(["id"])
                    .default_sort("id")
                    .get()
                    .await
                    .unwrap();
                assert_eq!(ids(&users), expected, "{request}");
            }
        })
        .await;
}

#[tokio::test]
async fn boolean_defaults_ignored_and_nullable_filters_use_real_sql_values() {
    app()
        .scope(async || {
            let users = query("filter[active]=false")
                .allowed_filters([AllowedFilter::exact("active").default(true)])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [2]);
            let users = query("filter[active]=true,false")
                .allowed_filters([AllowedFilter::exact("active")])
                .allowed_sorts(["id"])
                .default_sort("id")
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [1, 2, 3, 4, 5]);
            let users = query("")
                .allowed_filters([AllowedFilter::exact("name").default("Jane")])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [2]);
            let users = query("filter[name]=ignored,Jane")
                .allowed_filters([AllowedFilter::exact("name").ignore([json!("ignored")])])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [2]);
            let users = query("filter[nickname]=")
                .allowed_filters([AllowedFilter::exact("nickname").nullable()])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [1, 4, 5]);
        })
        .await;
}

#[tokio::test]
async fn operator_lists_preserve_and_or_boundaries() {
    app()
        .scope(async || {
            let users = query("filter[score]=>=40,<=70")
                .allowed_filters([AllowedFilter::operator("score", FilterOperator::Dynamic)])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [1, 2]);
            let users = query("filter[score]=<30,>70")
                .allowed_filters([
                    AllowedFilter::operator("score", FilterOperator::Dynamic).or_values()
                ])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [3, 4]);
            let result = query("filter[score]=>")
                .allowed_filters([
                    AllowedFilter::operator("score", FilterOperator::Dynamic).nullable()
                ])
                .get()
                .await;
            assert!(matches!(result, Err(Error::OrderedNullComparison)));
        })
        .await;
}

#[tokio::test]
async fn delimiter_configuration_and_aliases_apply_to_native_subjects() {
    app()
        .scope(async || {
            let request =
                QueryBuilderRequest::from_query("filter[label]=John|Jane&sort=-points").unwrap();
            let users = QueryBuilder::new(User::query().filter(User::active.eq(true)), request)
                .config(Config {
                    delimiter: "|".into(),
                    ..Config::default()
                })
                .allowed_filters([AllowedFilter::exact("label").internal_name("name")])
                .allowed_sorts([AllowedSort::field("points").internal_name("score")])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [1]);
            let users = query("filter[name][]=John&filter[name][]=Jane")
                .allowed_filters([AllowedFilter::exact("name").delimiter(";")])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [1, 2]);
        })
        .await;
}

#[tokio::test]
async fn native_subject_ordering_connection_and_grouped_constraints_are_preserved() {
    app()
        .scope(async || {
            let subject = User::query()
                .connection("sqlite")
                .filter(User::active.eq(true))
                .order_by(User::score.desc());
            let users = QueryBuilder::new(subject.clone(), QueryBuilderRequest::default())
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [3, 1, 5, 4]);

            let users = QueryBuilder::new(
                subject.clone(),
                QueryBuilderRequest::from_query("sort=id").unwrap(),
            )
            .allowed_sorts(["id"])
            .get()
            .await
            .unwrap();
            assert_eq!(ids(&users), [1, 3, 4, 5]);

            let users = QueryBuilder::new(
                subject.clone(),
                QueryBuilderRequest::from_query("sort=secret").unwrap(),
            )
            .config(Config {
                disable_invalid_sort_query_exception: true,
                ..Config::default()
            })
            .get()
            .await
            .unwrap();
            assert_eq!(ids(&users), [3, 1, 5, 4]);

            let users = QueryBuilder::new(
                subject,
                QueryBuilderRequest::from_query("filter[search]=John").unwrap(),
            )
            .allowed_filters([AllowedFilter::callback("search", |query, value| {
                let text = value.as_str().unwrap();
                Ok(query.filter(User::name.contains(text) | User::nickname.contains(text)))
            })])
            .get()
            .await
            .unwrap();
            assert_eq!(ids(&users), [3, 1]);

            assert!(matches!(
                query("").default_sort("score").get().await,
                Err(Error::NotAllowed { kind: "sorts", .. })
            ));
        })
        .await;
}

#[tokio::test]
async fn pagination_counts_filtered_rows_and_preserves_order_and_relations() {
    app()
        .scope(async || {
            let builder = query("filter[active]=true&include=posts")
                .allowed_filters([AllowedFilter::exact("active")])
                .allowed_sorts(["score"])
                .default_sort("-score")
                .allowed_includes([AllowedInclude::callback("posts", |query| {
                    Ok(query.with(User::posts))
                })]);
            let page = builder.paginate(2, 2).await.unwrap();
            assert_eq!(
                (page.total(), page.last_page(), page.current_page()),
                (4, 2, 2)
            );
            assert_eq!(ids(page.items()), [5, 4]);
            assert_eq!(builder.count().await.unwrap(), 4);
            assert_eq!(builder.first().await.unwrap().unwrap().id, 3);
            assert_eq!(builder.get().await.unwrap()[0].posts.len(), 1);
            for (size, page) in [(0, 1), (1, 0), (u64::MAX, 3)] {
                assert!(matches!(
                    builder.paginate(size, page).await,
                    Err(Error::InvalidPagination)
                ));
            }
        })
        .await;
}

#[tokio::test]
async fn sparse_table_results_use_native_from_row_and_paginator() {
    app()
        .scope(async || {
            let builder = QueryBuilder::new(
                db::table("users"),
                QueryBuilderRequest::from_query("fields[users]=id,name&sort=-id").unwrap(),
            )
            .allowed_fields(["users.id", "users.name"])
            .allowed_sorts(["id"]);
            let native = builder.build().unwrap();
            let rows: Vec<(i64, String)> = native.get().await.unwrap();
            assert_eq!(rows[0], (5, "100xx literal".into()));
            let page = native.paginate::<(i64, String)>(2).page(2).await.unwrap();
            assert_eq!(page.items(), [(3, "Alice John".into()), (2, "Jane".into())]);
            assert_eq!(page.total(), 5);
            assert_eq!(native.first::<(i64, String)>().await.unwrap().unwrap().0, 5);
            let rows: Vec<(i64, String)> = QueryBuilder::new(
                db::table("users"),
                QueryBuilderRequest::from_query("fields=id,name&filter[name]=JOHN&sort=-id")
                    .unwrap(),
            )
            .allowed_fields(["id", "name"])
            .allowed_filters([AllowedFilter::partial("name", User::name)])
            .allowed_sorts(["id"])
            .build()
            .unwrap()
            .get()
            .await
            .unwrap();
            assert_eq!(rows, [(3, "Alice John".into()), (1, "John".into())]);
            assert!(matches!(
                query("fields[users]=id").get().await,
                Err(Error::NotAllowed { kind: "fields", .. })
            ));
        })
        .await;
}

#[laravel::test(app = common::app)]
async fn empty_or_malformed_field_requests_fail_before_callbacks() {
    let config = Config {
        parameters: Parameters {
            fields: "columns".into(),
            ..Parameters::default()
        },
        ..Config::default()
    };
    for fields in [
        json!({"users":{"id":1}}),
        json!([["id"]]),
        json!([]),
        json!(""),
        Value::Null,
    ] {
        let request =
            QueryBuilderRequest::new(json!({"columns":fields,"filter":{"check":"yes"}})).unwrap();
        let result = QueryBuilder::new(db::table("users"), request)
            .config(config.clone())
            .allowed_fields(["users.id"])
            .allowed_filters([AllowedFilter::callback("check", |_, _| {
                panic!("must validate fields first")
            })])
            .build();
        assert!(matches!(result, Err(Error::EmptyFieldSelection)));
    }
    for query in [
        "columns[users][id]=1",
        "columns[]=",
        "columns=,",
        "columns[users][]=",
    ] {
        let request = QueryBuilderRequest::from_query(query).unwrap();
        assert!(matches!(
            QueryBuilder::new(db::table("users"), request)
                .config(config.clone())
                .allowed_fields(["users.id"])
                .build(),
            Err(Error::EmptyFieldSelection)
        ));
    }
    let rows: Vec<(i64, String)> = QueryBuilder::new(
        db::table("users").select(["id", "name"]),
        QueryBuilderRequest::default(),
    )
    .config(config)
    .allowed_fields(["id"])
    .build()
    .unwrap()
    .get()
    .await
    .unwrap();
    assert_eq!(rows.len(), 5);
}

#[tokio::test]
async fn ignored_unknown_names_do_not_grant_access_or_lose_valid_filters() {
    app()
        .scope(async || {
            let users = query("filter[name]=Jane&filter[secret]=x&include=secret&sort=secret")
                .config(Config {
                    disable_invalid_filter_query_exception: true,
                    disable_invalid_sort_query_exception: true,
                    disable_invalid_include_query_exception: true,
                    ..Config::default()
                })
                .allowed_filters([AllowedFilter::exact("name")])
                .get()
                .await
                .unwrap();
            assert_eq!(ids(&users), [2]);
        })
        .await;
}

#[tokio::test]
async fn callback_errors_and_database_errors_are_propagated() {
    app()
        .scope(async || {
            let result = query("filter[scope]=x")
                .allowed_filters([AllowedFilter::callback("scope", |query, value| {
                    let score: i64 = serde_json::from_value(value.clone())?;
                    Ok(query.filter(User::score.eq(score)))
                })])
                .get()
                .await;
            assert!(matches!(result, Err(Error::Json(error)) if error.is_data()));

            let error = query("sort=broken")
                .allowed_sorts([AllowedSort::field("broken").internal_name("users.missing")])
                .get()
                .await
                .unwrap_err();
            assert!(matches!(error, Error::Framework(error) if error.chain().next().is_some()));
        })
        .await;
}
