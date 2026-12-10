use std::sync::atomic::{AtomicU64, Ordering};

use rmcp::{
    ErrorData, Peer, RoleServer,
    handler::server::{tool::Extension, wrapper::Parameters},
    model::{CallToolResponse, ProgressNotificationParam, RequestMetaObject},
    schemars, tool, tool_router,
};

use super::Server;
use crate::mcp::error::tool_failure;
use laravel::axum::http::request::Parts;

pub(crate) struct FixtureService(pub u64);

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct Probe {
    delay_ms: u64,
    #[serde(default)]
    restricted: bool,
}

async fn context_id() -> u64 {
    laravel::once(|| async {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        NEXT.fetch_add(1, Ordering::Relaxed)
    })
    .await
}

#[tool_router(router = probe_routes, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Fixture only: query Laravel's database and observe request-local memoization"
    )]
    async fn probe(
        &self,
        Parameters(input): Parameters<Probe>,
        peer: Peer<RoleServer>,
        meta: RequestMetaObject,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResponse, ErrorData> {
        let identity = parts
            .extensions
            .get::<crate::mcp::auth::Identity>()
            .map(|identity| identity.0);
        if input.restricted && identity != Some("alice") {
            return tool_failure("fixture policy denied this operation");
        }
        let before = context_id().await;
        if let Some(token) = meta.get_progress_token() {
            peer.notify_progress(ProgressNotificationParam::new(token, 0.0))
                .await
                .map_err(|_| ErrorData::internal_error("fixture progress failed", None))?;
        }
        tokio::time::sleep(std::time::Duration::from_millis(input.delay_ms.min(5000))).await;
        let after = context_id().await;
        let Ok(connection) = laravel::db::connection("sqlite") else {
            return tool_failure("Laravel did not configure the SQLite connection");
        };
        let Ok(Some(value)) = connection.query("select 6 * 7").scalar::<i64>().await else {
            return tool_failure("SQLite query failed");
        };
        let Ok(service) = laravel::container::resolve::<FixtureService>().await else {
            return tool_failure("Laravel did not resolve the fixture service");
        };
        Ok(rmcp::model::CallToolResult::structured(serde_json::json!({"before": before, "after": after, "value": value, "service": service.0, "identity": identity, "credential_forwarded": parts.headers.contains_key("authorization"), "pid": std::process::id()})).into())
    }
}
