// Dummy identities for the isolated fixture only. Never ship these credentials.
use laravel::axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

pub(crate) const ENABLED: bool = true;

#[derive(Clone)]
pub(crate) struct Identity(pub &'static str);

pub(super) async fn authenticate(headers: &HeaderMap) -> Result<Identity, Response> {
    let service = laravel::container::resolve::<super::FixtureService>()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE.into_response())?;
    assert_eq!(service.0, 42);
    match headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    {
        Some("Bearer fixture-alice") => Ok(Identity("alice")),
        Some("Bearer fixture-bob") => Ok(Identity("bob")),
        _ => Err((StatusCode::UNAUTHORIZED, [("www-authenticate", "Bearer")]).into_response()),
    }
}
