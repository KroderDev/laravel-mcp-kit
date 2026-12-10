use rmcp::{ServiceExt, model::CallToolRequestParams, serde_json, transport::StreamableHttpClientTransport};

#[path = "support/mcp_process.rs"]
mod mcp_process;

#[tokio::test]
async fn independent_process_discovers_and_calls_tools() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mcp_process::Server::start(&[])?;
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let client = ().serve(StreamableHttpClientTransport::from_uri(server.url.as_str())).await?;
        let tools = client.list_all_tools().await?;
        assert!(tools.iter().any(|tool| tool.name == "greet"));
        let args = serde_json::json!({"name": "Laravel"});
        let result = client.call_tool(CallToolRequestParams::new("greet")
            .with_arguments(args.as_object().unwrap().clone())).await?;
        assert_ne!(result.is_error, Some(true));
        assert_eq!(result.content[0].as_text().unwrap().text, "Hello, Laravel!");
        client.cancel().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }).await??;
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}
