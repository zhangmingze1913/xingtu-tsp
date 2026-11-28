//! Opt-in Redis terminal cache round-trip.
//!
//! Kiri:
//!   docker --context kiri run -d --name tsp-redis -p 16379:6379 redis:7-alpine
//!   $env:TSP_TEST_REDIS_URL='redis://127.0.0.1:16379/'
//!   cargo test --test redis_cache

use xingtu_tsp::{cluster::Cluster, db::Db};

#[tokio::test]
async fn terminal_cache_roundtrip_and_invalidate() {
    let Ok(url) = std::env::var("TSP_TEST_REDIS_URL") else {
        return;
    };
    let db = Db::in_memory().await.expect("db");
    let terminal = db
        .register_jt_terminal("013800000077", "cache-model", "cache-auth")
        .await
        .expect("terminal");
    let cluster = Cluster::connect(&url, "cache-test", "api")
        .await
        .expect("redis");

    cluster.cache_terminal(&terminal).await;
    let cached = cluster
        .cached_terminal("013800000077")
        .await
        .expect("cached");
    assert_eq!(cached.phone, terminal.phone);
    assert_eq!(cached.model, terminal.model);

    cluster.invalidate_terminal("013800000077").await;
    assert!(cluster.cached_terminal("013800000077").await.is_none());
}
