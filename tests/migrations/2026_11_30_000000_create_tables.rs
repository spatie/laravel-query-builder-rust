use std::hash::{DefaultHasher, Hash, Hasher};

pub fn migrations() -> laravel::db::Migrations {
    let mut build = DefaultHasher::new();
    include_str!("2026_11_30_000000_create_tables.rs").hash(&mut build);
    laravel::db::Migrations::__new(
        build.finish(),
        cfg!(test),
        vec![laravel::db::__Migration::__new(
            "2026_11_30_000000_create_tables",
            laravel::db::__Step::Transaction(|tx| {
                Box::pin(async move {
                    tx.schema()
                        .create("users", |table| {
                            table.id();
                            table.string("name");
                            table.big_integer("score");
                            table.boolean("active");
                            table.string("nickname").nullable();
                        })
                        .await?;
                    tx.schema()
                        .create("posts", |table| {
                            table.id();
                            table.foreign_id("user_id").constrained();
                            table.string("title");
                            table.big_integer("views");
                        })
                        .await?;
                    tx.schema()
                        .create("comments", |table| {
                            table.id();
                            table.foreign_id("post_id").constrained();
                            table.string("body");
                        })
                        .await
                })
            }),
        )],
    )
}
