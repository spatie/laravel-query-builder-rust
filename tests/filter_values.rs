//! Public filter normalization, ignored values and grouped conditions.

mod common;

use common::*;
use spatie_query_builder::*;

#[laravel::test(app = common::app)]
async fn operator_filters_compare_both_sides_of_a_boundary() {
    for (operator, value, expected) in [
        (FilterOperator::Equal, "40", vec![1]),
        (FilterOperator::NotEqual, "40", vec![2, 3, 4, 5]),
        (FilterOperator::LessThan, "40", vec![4, 5]),
        (FilterOperator::GreaterThan, "40", vec![2, 3]),
        (FilterOperator::LessThanOrEqual, "40", vec![1, 4, 5]),
        (FilterOperator::GreaterThanOrEqual, "40", vec![1, 2, 3]),
        (FilterOperator::Dynamic, "=40", vec![1]),
        (FilterOperator::Dynamic, "<>40", vec![2, 3, 4, 5]),
        (FilterOperator::Dynamic, "<=40", vec![1, 4, 5]),
        (FilterOperator::Dynamic, ">=40", vec![1, 2, 3]),
    ] {
        let users = query(&format!("filter[score]={value}&sort=id"))
            .allowed_filters([AllowedFilter::operator("score", operator)])
            .allowed_sorts(["id"])
            .get()
            .await
            .unwrap();

        assert_eq!(ids(&users), expected, "{operator:?}: {value}");
    }
}

#[laravel::test(app = common::app)]
fn invalid_filter_values_return_typed_errors() {
    let request =
        QueryBuilderRequest::new(json!({"filter": {"name": {"nested": "Jane"}}})).unwrap();
    let result = QueryBuilder::new(User::query(), request)
        .allowed_filters([AllowedFilter::exact("name")])
        .build();
    assert!(matches!(result, Err(Error::ExpectedScalar)));

    let result = query("filter[name]=")
        .allowed_filters([AllowedFilter::partial("name", User::name).nullable()])
        .build();
    assert!(matches!(result, Err(Error::ExpectedText)));

    let request = QueryBuilderRequest::new(json!({"filter": {"score": 40}})).unwrap();
    let result = QueryBuilder::new(User::query(), request)
        .allowed_filters([AllowedFilter::operator("score", FilterOperator::Dynamic)])
        .build();
    assert!(matches!(result, Err(Error::InvalidDynamicOperator)));
}

#[laravel::test(app = common::app)]
async fn nullable_filters_only_match_explicit_nulls() {
    let filter = || AllowedFilter::exact("nickname").nullable();
    let users = query("filter[nickname][1]=JJ")
        .allowed_filters([filter()])
        .get()
        .await
        .unwrap();
    assert_eq!(ids(&users), [2]);

    let request = QueryBuilderRequest::new(json!({"filter":{"nickname":[null,"JJ"]}})).unwrap();
    let users = QueryBuilder::new(User::query().order_by(User::id.asc()), request)
        .allowed_filters([filter()])
        .get()
        .await
        .unwrap();
    assert_eq!(ids(&users), [1, 2, 4, 5]);
}

// Cases adapted from FilterTest.php at spatie/laravel-query-builder@3070dfc.
#[laravel::test(app = common::app)]
async fn callbacks_preserve_list_shape_and_remove_ignored_values_recursively() {
    for (input, expected) in [
        (json!(["skip", "Jane"]), json!(["Jane"])),
        (json!([["skip", "Jane"], ["skip"]]), json!([["Jane"]])),
        (
            json!({"start": "2016-01-01", "end": "skip"}),
            json!({"start": "2016-01-01"}),
        ),
        (
            json!({"keep": {"inactive": false, "active": true, "skip": "skip"}}),
            json!({"keep": {"inactive": false, "active": true}}),
        ),
    ] {
        QueryBuilder::new(
            User::query(),
            QueryBuilderRequest::new(json!({"filter": {"conditions": input}})).unwrap(),
        )
        .allowed_filters([AllowedFilter::callback("conditions", move |query, value| {
            assert_eq!(value, &expected);
            Ok(query.filter(User::id.eq(2)))
        })
        .ignore([json!("skip")])])
        .get()
        .await
        .map(|users| assert_eq!(ids(&users), [2]))
        .unwrap();
    }
}

#[laravel::test(app = common::app)]
async fn repeated_ignore_accumulates_and_boolean_strings_match_only_their_boolean() {
    let users = query("filter[active]=false")
        .allowed_filters([AllowedFilter::exact("active")
            .ignore([json!(null), json!("")])
            .ignore([json!("true")])])
        .get()
        .await
        .unwrap();
    assert_eq!(ids(&users), [2]);

    let count = query("filter[active]=false")
        .allowed_filters([AllowedFilter::callback("active", |_, _| {
            panic!("ignored value reached callback")
        })
        .ignore([json!("false")])
        .nullable()])
        .count()
        .await
        .unwrap();
    assert_eq!(count, 5);

    let count = query("filter[name]=John")
        .allowed_filters([AllowedFilter::callback("name", |_, _| {
            panic!("ignored value reached callback")
        })
        .ignore([json!("John")])
        .ignore([json!(["Jane", "other"])])])
        .count()
        .await
        .unwrap();
    assert_eq!(count, 5);
}

#[laravel::test(app = common::app)]
async fn text_lists_skip_empty_and_malformed_members_without_losing_valid_siblings() {
    for input in [json!(["", "Jane"]), json!([{}, ["John"], "Jane"])] {
        let users = QueryBuilder::new(
            User::query(),
            QueryBuilderRequest::new(json!({"filter": {"name": input}})).unwrap(),
        )
        .allowed_filters([AllowedFilter::partial("name", User::name)])
        .get()
        .await
        .unwrap();
        assert_eq!(ids(&users), [2]);
    }
}

#[laravel::test(app = common::app)]
async fn grouped_search_preserves_and_or_boundaries_and_application_constraints() {
    // FiltersGroupTest.php: broadcast one value, OR within each group, AND between groups.
    laravel::model::create!(User {
        name: "John",
        score: 100,
        active: false,
        nickname: Some("Ali"),
    })
    .await
    .unwrap();
    let users = QueryBuilder::new(
        User::query().filter(User::active.eq(true)),
        QueryBuilderRequest::from_query("filter[q]=John&filter[other]=Ali").unwrap(),
    )
    .allowed_filters([
        AllowedFilter::callback("q", |query, value| {
            let text = value.as_str().unwrap();
            Ok(query.filter(User::name.contains(text) | User::nickname.contains(text)))
        }),
        AllowedFilter::callback("other", |query, value| {
            let text = value.as_str().unwrap();
            Ok(query.filter(User::name.contains(text) | User::nickname.contains(text)))
        }),
    ])
    .get()
    .await
    .unwrap();
    assert_eq!(ids(&users), [3]);

    let users = query("filter[q]=John")
        .allowed_filters([AllowedFilter::callback("q", |query, value| {
            let text = value.as_str().unwrap();
            Ok(query.filter(User::name.contains(text) & User::nickname.contains(text)))
        })])
        .get()
        .await
        .unwrap();
    assert!(users.is_empty());
}

#[laravel::test(app = common::app)]
async fn numeric_url_operands_bind_with_the_declared_type() {
    let exact = query("filter[id]=01,2&sort=id")
        .allowed_filters([AllowedFilter::exact("id").parse_strings_as::<i64>()])
        .allowed_sorts(["id"]);
    let sql = exact.build().unwrap().to_sql().unwrap();
    assert_eq!(sql.bindings(), &[1_i64.into(), 2_i64.into()]);
    assert_eq!(ids(&exact.get().await.unwrap()), [1, 2]);

    let range = query("filter[score]=>=40,<80").allowed_filters([AllowedFilter::operator(
        "score",
        FilterOperator::Dynamic,
    )
    .parse_strings_as::<i64>()]);
    assert_eq!(
        range.build().unwrap().to_sql().unwrap().bindings(),
        &[40_i64.into(), 80_i64.into()]
    );
    assert_eq!(range.count().await.unwrap(), 2);
    let code = query("filter[name]=0042").allowed_filters([AllowedFilter::exact("name")]);
    assert_eq!(
        code.build().unwrap().to_sql().unwrap().bindings(),
        &["0042".into()]
    );
    let untyped = query("filter[active]=true")
        .allowed_filters([AllowedFilter::exact("active").delimiter("e")]);
    assert_eq!(untyped.count().await.unwrap(), 4);
    for invalid in ["unknown", "true", "1,false"] {
        assert!(matches!(
            query(&format!("filter[id]={invalid}"))
                .allowed_filters([AllowedFilter::exact("id").parse_strings_as::<i64>()])
                .build(),
            Err(Error::InvalidFilterOperand("i64"))
        ));
    }
}
