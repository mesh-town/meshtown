//! The node page has no service worker. A browser asks the port of the page for a worker script when a
//! worker is registered there. The node answers each such request with a script that removes the worker.

use axum::extract::Request;
use axum::http::{header, HeaderName, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

#[cfg(test)]
#[path = "worker_reset_tests.rs"]
mod tests;

const SCRIPT: &str = "\
self.addEventListener(\"install\", () => self.skipWaiting());
self.addEventListener(\"activate\", (event) => event.waitUntil(self.registration.unregister()));
";

/// Answers a `GET` with `Service-Worker: script` on any path. It passes all other requests on.
pub(super) async fn reset_worker_script(req: Request, next: Next) -> Response {
    if !asks_for_worker_script(&req) {
        return next.run(req).await;
    }
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            // Without this header the browser keeps a worker that a script in a folder registered.
            (HeaderName::from_static("service-worker-allowed"), "/"),
        ],
        SCRIPT,
    )
        .into_response()
}

fn asks_for_worker_script(req: &Request) -> bool {
    req.method() == Method::GET
        && req
            .headers()
            .get("service-worker")
            .is_some_and(|value| value == "script")
}
