//! Serves the built web app next to the API. The files are public; every API route still
//! requires the access token.

use std::path::Path;

use axum::{
    Router,
    http::{HeaderValue, header},
    middleware,
    response::Response,
};
use tower_http::services::ServeDir;

/// The app only ever talks to Studio itself and never loads anything remote.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' data:; \
     object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub fn with_web(api: Router, dist: &Path) -> Router {
    let files = Router::new()
        .fallback_service(ServeDir::new(dist))
        .layer(middleware::map_response(protect));
    api.merge(files)
}

async fn protect(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}
