use std::time::Duration;

use laravel::Application;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext},
    model::{CallToolRequestParams, CallToolResponse, ServerCapabilities, ServerConfig},
    service::RequestContext,
    tool_handler,
};
use tokio_util::sync::CancellationToken;

use super::{context, error, tools};

#[derive(Clone)]
pub(super) struct Server {
    app: Application,
    stopping: CancellationToken,
    deadline: Duration,
    tool_router: ToolRouter<Self>,
}

impl Server {
    pub(super) fn new(app: Application, stopping: CancellationToken, deadline: Duration) -> Self {
        Self { app, stopping, deadline, tool_router: tools::router() }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let cancelled = ctx.ct.clone();
        let call = ToolCallContext::new(self, request, ctx);
        tokio::select! {
            biased;
            () = self.stopping.cancelled() => error::tool_failure("MCP server is shutting down"),
            () = cancelled.cancelled() => error::tool_failure("MCP request cancelled"),
            result = tokio::time::timeout(self.deadline, context::scope(&self.app, async || self.tool_router.call(call).await)) => {
                result.unwrap_or_else(|_| error::tool_failure("MCP tool deadline exceeded"))
            }
        }
    }
}
