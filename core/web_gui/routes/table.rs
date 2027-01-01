//! The route table of the node page: the router and the list of its paths. Every route goes through
//! `RouteTable::route`, so the list holds all paths that the page answers.

use std::sync::Arc;

use axum::http::{header, HeaderName, HeaderValue};
use axum::middleware;
use axum::routing::MethodRouter;
use axum::Router;
use tower::ServiceBuilder;
use tower_http::set_header::SetResponseHeaderLayer;

use super::helpers::{fallback_404, reject_mutations_while_stopping};
use super::worker_reset::reset_worker_script;
use crate::web_gui::http::{body_limit, reject_chunked};
use crate::web_gui::{guard, App};

const CSP: &str =
    "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self' https://api.github.com http://meshtown; img-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";

pub(crate) struct RouteTable {
    router: Router<Arc<App>>,
    /// For the tests that walk all paths.
    #[cfg_attr(not(test), allow(dead_code))]
    paths: Vec<String>,
}

impl RouteTable {
    pub(super) fn new() -> RouteTable {
        RouteTable {
            router: Router::new(),
            paths: Vec::new(),
        }
    }

    pub(crate) fn route(mut self, path: &str, handlers: MethodRouter<Arc<App>>) -> RouteTable {
        self.paths.push(path.to_string());
        self.router = self.router.route(path, handlers);
        self
    }

    #[cfg(test)]
    pub(super) fn paths(&self) -> &[String] {
        &self.paths
    }

    /// Adds the shared `fallback` (404) and a layer of headers and guards (order, outside to inside:
    /// headers → worker_reset → guard::guard_middleware → reject_chunked → body_limit →
    /// reject_mutations_while_stopping → handler). `worker_reset` answers before the guard: its answer
    /// is the same for all callers and holds no data.
    /// Add no routes to the result: they are outside the guard and outside the list of paths.
    pub(super) fn into_router(self, app: Arc<App>) -> Router {
        self.router
            .fallback(fallback_404)
            .layer(
                ServiceBuilder::new()
                    .layer(SetResponseHeaderLayer::overriding(
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("no-store"),
                    ))
                    .layer(SetResponseHeaderLayer::overriding(
                        HeaderName::from_static("x-content-type-options"),
                        HeaderValue::from_static("nosniff"),
                    ))
                    .layer(SetResponseHeaderLayer::overriding(
                        HeaderName::from_static("content-security-policy"),
                        HeaderValue::from_static(CSP),
                    ))
                    .layer(middleware::from_fn(reset_worker_script))
                    .layer(middleware::from_fn_with_state(
                        app.clone(),
                        guard::guard_middleware,
                    ))
                    .layer(middleware::from_fn(reject_chunked))
                    .layer(middleware::from_fn(body_limit))
                    .layer(middleware::from_fn_with_state(
                        app.clone(),
                        reject_mutations_while_stopping,
                    )),
            )
            .with_state(app)
    }
}
