use std::sync::atomic::{AtomicU64, Ordering};

use rmcp::{ErrorData, handler::server::wrapper::Parameters, model::CallToolResponse, schemars, tool, tool_router};

use super::Server;
use crate::mcp::error::tool_failure;

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct Probe {
    delay_ms: u64,
}

async fn context_id() -> u64 {
    laravel::once(|| async {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }).await
}

#[tool_router(router = probe_routes, vis = "pub(super)")]
impl Server {
    #[tool(description = "Fixture only: query Laravel's database and observe request-local memoization")]
    async fn probe(&self, Parameters(input): Parameters<Probe>) -> Result<CallToolResponse, ErrorData> {
        let before = context_id().await;
        tokio::time::sleep(std::time::Duration::from_millis(input.delay_ms.min(5000))).await;
        let after = context_id().await;
        let Ok(connection) = laravel::db::connection("sqlite") else {
            return tool_failure("Laravel did not configure the SQLite connection");
        };
        let Ok(Some(value)) = connection.query("select 6 * 7").scalar::<i64>().await else {
            return tool_failure("SQLite query failed");
        };
        Ok(rmcp::model::CallToolResult::structured(serde_json::json!({"before": before, "after": after, "value": value})).into())
    }
}
