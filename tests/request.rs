//! Request parsing, parameter configuration and URL encoding.

use proptest::prelude::*;
use spatie_query_builder::*;

#[test]
fn field_arrays_split_each_scalar_and_preserve_table_groups() {
    let request = QueryBuilderRequest::new(json!({
        "fields": ["id,name", "posts.title", ["password"], {"users": "password"}]
    }))
    .unwrap();
    let fields = request.fields(&Config::default());
    assert_eq!(fields.len(), 2);
    assert_eq!(fields["_"], ["id", "name"]);
    assert_eq!(fields["posts"], ["title"]);
}

#[test]
fn request_supports_body_arrays_booleans_nested_fields_and_parameter_names() {
    let request = QueryBuilderRequest::new(json!({
        "where": {
            "active": "false",
            "nested": {"yes": "true", "zero": "0"}
        },
        "order": [12, -7, 1.5, true, false, "", null, {"x": 1}, "name"],
        "fields": "id,name,posts.id,posts.comments.body"
    }))
    .unwrap();
    let mut config = Config::default();
    config.parameters.filter = Some("where".into());
    config.parameters.sort = "order".into();
    assert_eq!(
        request.filters(&config),
        json!({"active":false,"nested":{"yes":true,"zero":"0"}})
            .as_object()
            .unwrap()
            .clone()
    );
    assert_eq!(request.sorts(&config), vec!["12", "-7", "1.5", "1", "name"]);
    assert_eq!(request.fields(&config)["posts.comments"], vec!["body"]);
    config.parameters.filter = None;
    assert!(request.filters(&config).contains_key("where"));
    let request = QueryBuilderRequest::from_query(
        "include[]=posts&include[]=tags&fields[posts][]=id&fields[posts][]=title",
    )
    .unwrap();
    assert_eq!(request.includes(&config), vec!["posts", "tags"]);
    assert_eq!(request.fields(&config)["posts"], vec!["id", "title"]);
}

#[test]
fn sparse_url_arrays_preserve_index_order_last_writes_and_appends() {
    let request = QueryBuilderRequest::from_query(
        "filter[x][3][2]=late&filter[x][1]=first&filter[x][3][2]=last&filter[x][]=tail",
    )
    .unwrap();
    assert_eq!(
        request.data()["filter"]["x"],
        json!(["first", ["last"], "tail"])
    );
}

#[test]
fn empty_delimiters_preserve_literals_and_missing_values_stay_empty() {
    let config = Config {
        delimiter: String::new(),
        ..Config::default()
    };
    let request =
        QueryBuilderRequest::new(json!({"include":"posts,tags","fields":{"users":"id,name"}}))
            .unwrap();
    assert_eq!(request.includes(&config), vec!["posts,tags"]);
    assert_eq!(request.fields(&config)["users"], vec!["id,name"]);
    let request = QueryBuilderRequest::default();
    assert!(request.includes(&config).is_empty());
    assert!(request.fields(&config).is_empty());
}

#[test]
fn numeric_root_names_preserve_sibling_parameters_in_every_order() {
    for raw in [
        "0=x&filter[name]=Jane&sort=name",
        "filter[name]=Jane&0=x&sort=name",
        "filter[name]=Jane&sort=name&0=x",
    ] {
        let request = QueryBuilderRequest::from_query(raw).unwrap();
        assert_eq!(request.data()["0"], "x");
        assert_eq!(request.filters(&Config::default())["name"], "Jane");
        assert_eq!(request.sorts(&Config::default()), ["name"]);
    }
    let request = QueryBuilderRequest::from_query("01[2]=x&0=last&0=updated").unwrap();
    assert_eq!(request.data()["0"], "updated");
    assert!(request.data()["01"].is_array());
}

#[test]
fn malformed_requests_return_typed_errors() {
    assert!(matches!(
        QueryBuilderRequest::from_query("filter[x"),
        Err(Error::UnclosedParameter)
    ));
    assert!(matches!(
        QueryBuilderRequest::from_query("filter[x]bad=x"),
        Err(Error::MalformedParameter)
    ));
    assert!(matches!(
        QueryBuilderRequest::from_query("fields[999999999999999999999999999]=x"),
        Err(Error::InvalidArrayIndex)
    ));
    assert!(matches!(
        QueryBuilderRequest::new(json!(["name"])),
        Err(Error::ExpectedRequestObject)
    ));
}

#[test]
fn query_parameters_enforce_array_and_nesting_limits() {
    assert!(QueryBuilderRequest::from_query("filter[id][10000]=1").is_ok());
    assert!(matches!(
        QueryBuilderRequest::from_query("filter[id][10001]=1"),
        Err(Error::ArrayIndexTooLarge)
    ));
    assert!(QueryBuilderRequest::from_query(&format!("filter{}=1", "[x]".repeat(31))).is_ok());
    assert!(matches!(
        QueryBuilderRequest::from_query(&format!("filter{}=1", "[x]".repeat(32))),
        Err(Error::ParameterNestingTooDeep)
    ));
}

proptest! {
    #[test]
    fn query_string_round_trip_preserves_filter_literals(value in "[a-zA-Z0-9 %_\\\\&=+?'-]{0,120}") {
        let encoded = form_urlencoded::Serializer::new(String::new()).append_pair("filter[name]", &value).finish();
        let request = QueryBuilderRequest::from_query(&encoded).unwrap();
        let expected = match value.as_str() { "true" => json!(true), "false" => json!(false), _ => json!(value) };
        prop_assert_eq!(&request.filters(&Config::default())["name"], &expected);
    }
}
