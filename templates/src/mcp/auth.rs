use laravel::axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

// Enable only after implementing application authentication. Applies to loopback too.
pub(crate) const ENABLED: bool = false;

// Replace with the application's verified principal. Do not store raw credentials here.
#[derive(Clone)]
pub(crate) struct Identity;

// Runs in a fresh Laravel scope. Return an HTTP rejection or a verified identity.
// Apply resource-specific authorization from the tool's own Laravel scope.
pub(super) async fn authenticate(_headers: &HeaderMap) -> Result<Identity, Response> {
    Err(StatusCode::UNAUTHORIZED.into_response())
}
