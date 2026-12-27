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
        let args = serde_json::json!({"name": "Lucía"});
        let result = client.call_tool(CallToolRequestParams::new("greet")
            .with_arguments(args.as_object().unwrap().clone())).await?;
        assert_ne!(result.is_error, Some(true));
        assert_eq!(result.content[0].as_text().unwrap().text, "Hello, Lucía!");
        client.cancel().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }).await??;

    // The skill's dependency-free client should see the same server as the SDK.
    let probe = |tool: &str, args: &str| {
        std::process::Command::new("python3")
            .env("PYTHONIOENCODING", "ascii")
            .args(["tests/support/smoke.py", &server.url, tool, args])
            .output()
    };
    let output = probe("greet", r#"{"name":"Lucía"}"#)?;
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let response: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(response["tools"], serde_json::json!(["greet"]));
    assert_eq!(response["result"]["content"][0]["text"], "Hello, Lucía!");
    let missing = probe("greet", "{}")?;
    assert_eq!(missing.status.code(), Some(1), "missing name must fail");
    let response: serde_json::Value = serde_json::from_slice(&missing.stdout)?;
    assert_eq!(response["result"]["isError"], true);
    let unknown = probe("unlisted", "{}")?;
    assert_eq!(unknown.status.code(), Some(1));
    let error = String::from_utf8_lossy(&unknown.stderr);
    assert!(error.contains("not listed") && error.contains("greet"), "{error}");

    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}
