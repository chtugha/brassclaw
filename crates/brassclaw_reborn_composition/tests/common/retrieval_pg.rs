//! Real native retrieval fixtures. Initialization errors fail; no optional skip.
#[path = "native_pg.rs"]
mod server;

pub(crate) struct PgRig {
    pub(crate) pool: brassclaw_pg::PgPool,
    // Declared after the clone: keep the actual owner through all test queries,
    // then let its existing lifecycle close the pool and stop its own cluster.
    _server: server::NativePostgres,
}
impl PgRig {
    pub(crate) async fn start() -> Self {
        let server = server::NativePostgres::start().await;
        Self {
            pool: server.pool.as_ref().clone(),
            _server: server,
        }
    }
}
