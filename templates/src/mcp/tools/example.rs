use rmcp::{handler::server::wrapper::Parameters, schemars, serde, tool, tool_router};

use super::Server;

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(crate = "rmcp::serde")]
struct Greeting {
    name: String,
}

#[tool_router(router = example_routes, vis = "pub(super)")]
impl Server {
    #[tool(description = "Return a greeting")]
    fn greet(&self, Parameters(Greeting { name }): Parameters<Greeting>) -> String {
        format!("Hello, {name}!")
    }
}
