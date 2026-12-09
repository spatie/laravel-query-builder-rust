use laravel::{
    Application, db,
    model::{BelongsTo, HasMany, create, model},
};
use spatie_query_builder::*;

#[path = "../migrations/2026_11_30_000000_create_tables.rs"]
mod tables_migration;

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
    pub score: i64,
    pub active: bool,
    pub nickname: Option<String>,
    #[has_many]
    pub posts: HasMany<Post>,
}

#[model]
pub struct Post {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    pub views: i64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub comments: HasMany<Comment>,
}

#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}

pub fn migrations() -> db::Migrations {
    tables_migration::migrations()
}

pub fn app() -> Application {
    Application::configure()
        // Keep the rebased memory filename free of Windows drive prefixes and backslashes.
        .for_testing("./")
        .with_env("DB_CONNECTION", "sqlite")
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .seed(seed)
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/users", users);
                route.post("/users", users);
            });
        })
        .create()
}

async fn seed() -> laravel::Result<()> {
    for (name, score, active, nickname) in [
        ("John", 40, true, None),
        ("Jane", 70, false, Some("JJ")),
        ("Alice John", 90, true, Some("Ali")),
        ("100%_\\ literal", 10, true, None),
        ("100xx literal", 30, true, None),
    ] {
        create!(User {
            name,
            score,
            active,
            nickname
        })
        .await?;
    }
    for (user_id, title, views) in [
        (1, "Rust", 10),
        (1, "PHP", 30),
        (2, "Rust", 20),
        (3, "Other", 5),
    ] {
        create!(Post {
            user_id,
            title,
            views
        })
        .await?;
    }
    create!(Comment {
        post_id: 1,
        body: "Great"
    })
    .await?;
    Ok(())
}

pub fn query(request: &str) -> QueryBuilder<User> {
    QueryBuilder::new(
        User::query(),
        QueryBuilderRequest::from_query(request).unwrap(),
    )
}

pub fn ids(users: &[User]) -> Vec<i64> {
    users.iter().map(|user| user.id).collect()
}

async fn users(request: laravel::http::Request) -> laravel::Result<laravel::http::Json<Vec<User>>> {
    let run = async {
        QueryBuilder::new(User::query(), QueryBuilderRequest::from_request(&request)?)
            .allowed_filters([
                AllowedFilter::partial("name", User::name),
                AllowedFilter::exact("active"),
            ])
            .allowed_sorts(["score", "id"])
            .allowed_includes([AllowedInclude::callback("posts", |query| {
                Ok(query.with(User::posts))
            })])
            .get()
            .await
    }
    .await;
    run.map(laravel::http::Json)
        .map_err(|error| laravel::Error::new(400, error))
}
