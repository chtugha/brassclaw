//! Host shutdown ends read-only SSE bodies; ordinary requests still drain.

use axum::{
    Router,
    body::Body,
    extract::Request,
    http::header::{CONTENT_LENGTH, CONTENT_TYPE},
    middleware::{self, Next},
    response::Response,
};
use futures::StreamExt;
use tokio::sync::watch;

pub(super) fn close_on_shutdown(router: Router, shutdown: watch::Receiver<bool>) -> Router {
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let mut shutdown = shutdown.clone();
        async move {
            let response = next.run(request).await;
            let is_sse = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| {
                    value.split(';').next().is_some_and(|media_type| {
                        media_type.trim().eq_ignore_ascii_case("text/event-stream")
                    })
                });
            if !is_sse {
                return response;
            }
            let (mut parts, body) = response.into_parts();
            parts.headers.remove(CONTENT_LENGTH);
            let until_shutdown = async move {
                if *shutdown.borrow() {
                    return;
                }
                // Sender loss also ends host-owned subscriptions, matching the
                // serve loop's shutdown-channel ownership contract.
                let _ = shutdown.wait_for(|requested| *requested).await;
            };
            Response::from_parts(
                parts,
                Body::from_stream(body.into_data_stream().take_until(until_shutdown)),
            )
        }
    }))
}
