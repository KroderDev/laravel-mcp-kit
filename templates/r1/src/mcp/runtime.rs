use std::{future::IntoFuture, io, sync::Arc};

use laravel::{
    Application, axum,
    axum::{
        Router,
        extract::{Request, State},
        http::{StatusCode, header},
        middleware::{self, Next},
        response::{IntoResponse, Response},
        routing::get,
    },
    console::Console,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use tokio::{net::TcpListener, sync::Semaphore, time::timeout};
use tokio_util::sync::CancellationToken;

use super::{auth, context, server::Server};
use crate::config::mcp::Settings;

pub(crate) async fn serve(
    app: Application,
    console: &mut Console,
    settings: Settings,
) -> io::Result<()> {
    let shutdown = console.trap_shutdown()?;
    let listener = TcpListener::bind(settings.bind).await?;
    let stopping = CancellationToken::new();
    let tools = Arc::new(Semaphore::new(settings.max_tools as usize));
    let sdk_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .enforce_origin_validation()
        .with_allowed_hosts(settings.allowed_hosts)
        .with_allowed_origins(settings.allowed_origins)
        .with_max_request_body_bytes(settings.max_body_bytes)
        .with_cancellation_token(stopping.child_token());
    let server = Server::new(
        app.clone(),
        stopping.clone(),
        tools.clone(),
        settings.tool_timeout,
    );
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        sdk_config,
    );
    let router = Router::new()
        .route_service("/mcp", service)
        .route_layer(middleware::from_fn_with_state(
            RequestLimits {
                app,
                slots: Arc::new(Semaphore::new(settings.max_concurrent)),
                deadline: settings.request_timeout,
                stopping: stopping.clone(),
            },
            admit_request,
        ))
        .route("/healthz", get(|| async { StatusCode::NO_CONTENT }))
        .route(
            "/readyz",
            get({
                let stopping = stopping.clone();
                move || async move {
                    if stopping.is_cancelled() {
                        StatusCode::SERVICE_UNAVAILABLE
                    } else {
                        StatusCode::NO_CONTENT
                    }
                }
            }),
        );

    let addr = listener.local_addr()?;
    tracing::info!(%addr, authentication = auth::ENABLED, "MCP listener started");
    console.line(format!("MCP listening on http://{addr}/mcp"));
    let serving = axum::serve(listener, router)
        .with_graceful_shutdown(stopping.clone().cancelled_owned())
        .into_future();
    tokio::pin!(serving);
    tokio::select! {
        result = &mut serving => {
            stopping.cancel();
            result
        },
        () = shutdown.wait() => {
            stopping.cancel();
            tracing::info!("MCP shutdown started");
            // Cancellation prevents new tool work. Acquire the full budget to witness
            // all existing tool futures (including SDK-spawned handlers) being dropped.
            let result = timeout(settings.shutdown_timeout, async {
                let (result, _drained) = tokio::join!(&mut serving, tools.acquire_many(settings.max_tools));
                result
            }).await;
            match result {
                Ok(result) => result,
                Err(_) => {
                    tracing::warn!("MCP shutdown deadline exceeded");
                    Err(io::Error::new(io::ErrorKind::TimedOut, "MCP shutdown deadline exceeded"))
                }
            }
        }
    }
}

#[derive(Clone)]
struct RequestLimits {
    app: Application,
    slots: Arc<Semaphore>,
    deadline: std::time::Duration,
    stopping: CancellationToken,
}

async fn admit_request(
    State(limits): State<RequestLimits>,
    mut request: Request,
    next: Next,
) -> Response {
    let Ok(_permit) = limits.slots.try_acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let dispatch = async move {
        if auth::ENABLED {
            let headers = request.headers().clone();
            match context::scope(&limits.app, async move || {
                auth::authenticate(&headers).await
            })
            .await
            {
                Ok(identity) => {
                    request.extensions_mut().insert(identity);
                }
                Err(response) => return response,
            }
        }
        request.headers_mut().remove(header::AUTHORIZATION);
        request.headers_mut().remove(header::COOKIE);
        next.run(request).await
    };
    tokio::select! {
        biased;
        () = limits.stopping.cancelled() => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        result = timeout(limits.deadline, dispatch) => match result {
            Ok(response) => response,
            Err(_) => StatusCode::GATEWAY_TIMEOUT.into_response(),
        }
    }
}
