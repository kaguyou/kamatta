//! PostgreSQL 接続プールとマイグレーション(backend/migrations/)。
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

/// `DATABASE_URL` に繋ぎ、マイグレーションを当てて接続プールを返す。
pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new().max_connections(5).connect(database_url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
