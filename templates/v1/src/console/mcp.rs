use laravel::{
    Application,
    config::Section,
    console::{Console, command},
};

use crate::{config::mcp::Mcp, mcp::runtime};

/// Serve MCP tools over a dedicated loopback Streamable HTTP listener.
#[command("mcp:serve", long_running)]
pub async fn serve(
    app: &Application,
    console: &mut Console,
    config: Section<Mcp>,
    /// Validate MCP configuration without binding a socket.
    #[arg(long)]
    check: bool,
) -> laravel::Result<()> {
    let settings = config.settings()?;
    if check {
        console.line("MCP configuration is valid.");
        return Ok(());
    }
    runtime::serve(app.clone(), console, settings).await?;
    Ok(())
}
