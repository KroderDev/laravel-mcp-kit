use rmcp::handler::server::router::tool::ToolRouter;

use super::server::Server;

mod example;

pub(super) fn router() -> ToolRouter<Server> {
    ToolRouter::new() + Server::example_routes()
}
