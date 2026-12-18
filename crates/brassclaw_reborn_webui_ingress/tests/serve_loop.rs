//! Caller-level test for `serve_webui_v2`: spin up the real serve
//! loop on a kernel-picked port, drive it with `reqwest`, then trigger
//! graceful shutdown and confirm the bind socket closes.
//!
//! The v2 gateway `Router` (auth / CORS / body-limit / rate-limit) is
//! tested separately in
//! `crates/brassclaw_reborn_composition/tests/webui_v2_serve.rs`. This
//! test focuses on the seam this crate owns — the listener-binding +
//! serve-loop + graceful-shutdown behaviour — by handing the ingress a
//! trivial axum `Router`.

use std::time::Duration;
use std::{convert::Infallible, net::SocketAddr, sync::Arc};

use axum::{Router, extract::ConnectInfo, routing::get};
use brassclaw_reborn_webui_ingress::{RebornWebuiServeOptions, serve_webui_v2};
use tokio::sync::oneshot;

#[tokio::test]
async fn shutdown_closes_open_sse_but_drains_ordinary_requests() {
    for drop_sender in [false, true] {
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let (bound_tx, bound_rx) = oneshot::channel();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let router = Router::new()
            .route(
                "/events",
                get(|| async {
                    axum::response::Sse::new(futures::stream::pending::<
                        Result<axum::response::sse::Event, Infallible>,
                    >())
                    .keep_alive(
                        axum::response::sse::KeepAlive::new().interval(Duration::from_millis(10)),
                    )
                }),
            )
            .route(
                "/ordinary",
                get({
                    let entered = entered.clone();
                    let release = release.clone();
                    move || {
                        let entered = entered.clone();
                        let release = release.clone();
                        async move {
                            entered.notify_one();
                            release.notified().await;
                            "ordinary request completed"
                        }
                    }
                }),
            );
        let serve_handle = tokio::spawn(serve_webui_v2(RebornWebuiServeOptions {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            router,
            shutdown: shutdown_rx,
            bound_addr_tx: Some(bound_tx),
        }));
        let bound = bound_rx.await.unwrap();
        let client = test_client();
        let mut events = client
            .get(format!("http://{bound}/events"))
            .send()
            .await
            .unwrap();
        assert_eq!(events.status(), 200);
        assert!(
            events.chunk().await.unwrap().is_some(),
            "actual SSE body started"
        );
        let ordinary = tokio::spawn(async move {
            client
                .get(format!("http://{bound}/ordinary"))
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap()
        });
        entered.notified().await;
        if drop_sender {
            drop(shutdown_tx);
        } else {
            shutdown_tx.send(()).unwrap();
        }
        tokio::time::timeout(Duration::from_secs(2), async {
            while events.chunk().await.unwrap().is_some() {}
        })
        .await
        .expect("SSE must close without waiting for the browser to disconnect");
        assert!(
            !serve_handle.is_finished(),
            "ordinary in-flight request must still drain"
        );
        release.notify_one();
        assert_eq!(ordinary.await.unwrap(), "ordinary request completed");
        tokio::time::timeout(Duration::from_secs(2), serve_handle)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }
}

async fn build_test_router() -> Router {
    Router::new()
        .route("/ping", get(|| async { "pong" }))
        .route(
            "/peer",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move { peer.ip().to_string() }),
        )
}

fn test_client() -> reqwest::Client {
    // macOS dev environments may inherit a system proxy (ClashX,
    // OrbStack, etc.) that 502s loopback URLs. Force no_proxy so the
    // test is hermetic regardless of the operator's shell env.
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .expect("test reqwest client builds")
}

#[tokio::test]
async fn serve_webui_v2_binds_and_serves_until_graceful_shutdown() {
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let (bound_tx, bound_rx) = oneshot::channel::<SocketAddr>();

    let router = build_test_router().await;
    let opts = RebornWebuiServeOptions {
        addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        router,
        shutdown: shutdown_rx,
        bound_addr_tx: Some(bound_tx),
    };

    let serve_handle = tokio::spawn(async move { serve_webui_v2(opts).await });

    // Wait until the serve loop reports the actual bound address.
    let bound = tokio::time::timeout(Duration::from_secs(2), bound_rx)
        .await
        .expect("bound_addr_tx must fire within 2s")
        .expect("serve loop must send a bound addr before serving");

    let url = format!("http://{bound}/ping");
    let response = test_client()
        .get(&url)
        .send()
        .await
        .expect("/ping request must succeed against the bound listener");
    assert_eq!(response.status().as_u16(), 200, "expected /ping → 200");
    let body = response.text().await.expect("body");
    assert_eq!(body, "pong", "handler must reach the bound serve loop");

    let peer_url = format!("http://{bound}/peer");
    let response = test_client()
        .get(&peer_url)
        .send()
        .await
        .expect("/peer request must succeed against the bound listener");
    assert_eq!(
        response.status().as_u16(),
        200,
        "ConnectInfo handler should be served"
    );
    let body = response.text().await.expect("peer body");
    assert_eq!(
        body, "127.0.0.1",
        "serve_webui_v2 must inject peer ConnectInfo from the TCP listener"
    );

    // Trigger graceful shutdown and confirm the serve future returns.
    shutdown_tx
        .send(())
        .expect("shutdown receiver must be open");
    let outcome = tokio::time::timeout(Duration::from_secs(2), serve_handle)
        .await
        .expect("serve loop must exit within 2s of graceful-shutdown signal")
        .expect("serve loop join handle must not panic");
    outcome.expect("serve loop must return Ok after graceful shutdown");
}

#[tokio::test]
async fn serve_webui_v2_returns_bind_error_when_address_unusable() {
    // 240.0.0.1 is in IANA-reserved future-use block — bind must fail
    // with a kernel error, which the ingress layer maps to the
    // `Bind { addr, source }` variant rather than panicking.
    let (_shutdown_tx, shutdown_rx) = oneshot::channel();
    let router = build_test_router().await;
    let opts = RebornWebuiServeOptions {
        addr: SocketAddr::from(([240, 0, 0, 1], 1)),
        router,
        shutdown: shutdown_rx,
        bound_addr_tx: None,
    };

    let result = serve_webui_v2(opts).await;
    assert!(
        result.is_err(),
        "binding to an unusable address must surface as Err, got Ok"
    );
}

#[tokio::test]
async fn serve_webui_v2_shuts_down_when_shutdown_sender_drops() {
    // Defensive: if the host code that owns the shutdown sender exits
    // without explicitly firing it, the serve loop should still
    // terminate (the `_ = shutdown.await` branch treats the closed
    // channel as a shutdown request). Without this contract, a host
    // bug could leave a listener pinned for the lifetime of the
    // process.
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let (bound_tx, bound_rx) = oneshot::channel::<SocketAddr>();

    let router = build_test_router().await;
    let opts = RebornWebuiServeOptions {
        addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        router,
        shutdown: shutdown_rx,
        bound_addr_tx: Some(bound_tx),
    };

    let serve_handle = tokio::spawn(async move { serve_webui_v2(opts).await });
    let _bound = tokio::time::timeout(Duration::from_secs(2), bound_rx)
        .await
        .expect("bound_addr_tx must fire")
        .expect("bound addr");

    drop(shutdown_tx);

    let outcome = tokio::time::timeout(Duration::from_secs(2), serve_handle)
        .await
        .expect("serve loop must exit within 2s of shutdown-sender drop")
        .expect("serve loop join handle must not panic");
    outcome.expect("serve loop must return Ok after shutdown-sender drop");
}
