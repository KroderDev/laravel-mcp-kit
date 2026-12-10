use rmcp::{ServiceExt, model::CallToolRequestParams, transport::StreamableHttpClientTransport};

#[path = "support/mcp_process.rs"]
mod mcp_process;

#[tokio::test]
async fn concurrent_calls_query_sqlite_in_distinct_laravel_scopes() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mcp_process::Server::start(&[("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])?;
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let (a, b) = tokio::try_join!(
            ().serve(StreamableHttpClientTransport::from_uri(server.url.as_str())),
            ().serve(StreamableHttpClientTransport::from_uri(server.url.as_str())),
        )?;
        assert!(a.list_all_tools().await?.iter().any(|tool| tool.name == "get_profile"));
        let added = a.call_tool(CallToolRequestParams::new("get_profile")).await?;
        assert_eq!(added.content[0].as_text().unwrap().text, "Tool implementation pending");
        let params = || CallToolRequestParams::new("probe").with_arguments(
            serde_json::json!({"delay_ms": 100}).as_object().unwrap().clone(),
        );
        let (left, right) = tokio::try_join!(a.call_tool_once(params()), b.call_tool_once(params()))?;
        let result = |response: rmcp::model::CallToolResponse| {
            let rmcp::model::CallToolResponse::Complete(response) = response else {
                panic!("expected a completed tool call: {response:?}");
            };
            assert_ne!(response.is_error, Some(true), "{response:?}");
            let data = response.structured_content.unwrap();
            assert_eq!(data["value"], 42);
            assert_eq!(data["before"], data["after"]);
            data["before"].as_u64().unwrap()
        };
        assert_ne!(result(left), result(right));
        a.cancel().await?;
        b.cancel().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }).await??;
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}
