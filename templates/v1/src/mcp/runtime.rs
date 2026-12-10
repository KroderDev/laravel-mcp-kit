use std::{future::IntoFuture, io, sync::Arc};

use laravel::{
    Application, axum,
    axum::{Router, extract::{Request, State}, http::StatusCode, middleware::{self, Next}, response::{IntoResponse, Response}},
    console::Console,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use tokio::{net::TcpListener, sync::Semaphore, time::timeout};
use tokio_util::sync::CancellationToken;

use super::server::Server;
use crate::config::mcp::Settings;

pub(crate) async fn serve(app: Application, console: &mut Console, settings: Settings) -> io::Result<()> {
    let shutdown = console.trap_shutdown()?;
    let listener = TcpListener::bind(settings.bind).await?;
    let stopping = CancellationToken::new();
    let sdk_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .enforce_origin_validation()
        .with_max_request_body_bytes(1024 * 1024)
        .with_cancellation_token(stopping.child_token());
    let server = Server::new(app, stopping.clone(), settings.request_timeout);
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        sdk_config,
    );
    let router = Router::new().route_service("/mcp", service).layer(middleware::from_fn_with_state(
        (Arc::new(Semaphore::new(settings.max_concurrent)), settings.request_timeout),
        admit_request,
    ));

    console.line(format!("MCP listening on http://{}/mcp", listener.local_addr()?));
    let serving = axum::serve(listener, router)
        .with_graceful_shutdown(stopping.clone().cancelled_owned())
        .into_future();
    tokio::pin!(serving);
    tokio::select! {
        result = &mut serving => result,
        () = shutdown.wait() => {
            stopping.cancel();
            timeout(settings.shutdown_timeout, &mut serving).await.map_err(|_| {
                io::Error::new(io::ErrorKind::TimedOut, "MCP listener shutdown deadline exceeded")
            })?
        }
    }
}

async fn admit_request(
    State((slots, deadline)): State<(Arc<Semaphore>, std::time::Duration)>,
    request: Request,
    next: Next,
) -> Response {
    // Add authentication middleware before making this endpoint reachable off-host.
    let Ok(_permit) = slots.try_acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    match timeout(deadline, next.run(request)).await {
        Ok(response) => response,
        Err(_) => StatusCode::GATEWAY_TIMEOUT.into_response(),
    }
}
