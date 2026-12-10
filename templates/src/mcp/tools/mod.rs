use rmcp::handler::server::router::tool::ToolRouter;

use super::server::Server;

mod example;

pub(super) fn router() -> ToolRouter<Server> {
    Server::example_routes()
}
