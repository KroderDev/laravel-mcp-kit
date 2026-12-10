use rmcp::{
    ServiceExt,
    model::CallToolRequestParams,
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};

#[path = "support/mcp_process.rs"]
mod mcp_process;

#[tokio::test]
async fn concurrent_calls_query_sqlite_in_distinct_laravel_scopes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mcp_process::Server::start(&[
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
    ])?;
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let transport = |token| {
            StreamableHttpClientTransport::from_config(
                StreamableHttpClientTransportConfig::with_uri(server.url.as_str())
                    .auth_header(token),
            )
        };
        let (a, b) = tokio::try_join!(
            ().serve(transport("fixture-alice")),
            ().serve(transport("fixture-bob"))
        )?;
        assert!(
            a.list_all_tools()
                .await?
                .iter()
                .any(|tool| tool.name == "get_profile")
        );
        let added = a
            .call_tool(CallToolRequestParams::new("get_profile"))
            .await?;
        assert_eq!(
            added.content[0].as_text().unwrap().text,
            "Tool implementation pending"
        );
        let params = || {
            CallToolRequestParams::new("probe").with_arguments(
                serde_json::json!({"delay_ms": 100})
                    .as_object()
                    .unwrap()
                    .clone(),
            )
        };
        let (left, right) =
            tokio::try_join!(a.call_tool_once(params()), b.call_tool_once(params()))?;
        let result = |response: rmcp::model::CallToolResponse, identity| {
            let rmcp::model::CallToolResponse::Complete(response) = response else {
                panic!("expected a completed tool call: {response:?}");
            };
            assert_ne!(response.is_error, Some(true), "{response:?}");
            let data = response.structured_content.unwrap();
            assert_eq!(data["value"], 42);
            assert_eq!(data["service"], 42);
            assert_eq!(data["identity"], identity);
            assert_eq!(data["credential_forwarded"], false);
            assert_eq!(data["before"], data["after"]);
            data["before"].as_u64().unwrap()
        };
        assert_ne!(result(left, "alice"), result(right, "bob"));
        let restricted = || {
            CallToolRequestParams::new("probe").with_arguments(
                serde_json::json!({"delay_ms": 0, "restricted": true})
                    .as_object()
                    .unwrap()
                    .clone(),
            )
        };
        let (allowed, denied) =
            tokio::try_join!(a.call_tool(restricted()), b.call_tool(restricted()))?;
        assert_eq!(allowed.structured_content.unwrap()["identity"], "alice");
        assert_eq!(denied.is_error, Some(true));
        assert_eq!(
            denied.content[0].as_text().unwrap().text,
            "fixture policy denied this operation"
        );
        a.cancel().await?;
        b.cancel().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    })
    .await??;
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}

#[tokio::test]
async fn initialized_sdk_client_can_switch_between_replicas()
-> Result<(), Box<dyn std::error::Error>> {
    use laravel::axum::{
        self, Router,
        body::Body,
        extract::{Request, State},
        http::{StatusCode, header},
        response::Response,
    };
    use tokio::sync::watch;

    // Bounded, fixture-only relay for ordinary JSON exchanges. Keep the SDK's
    // logical endpoint unchanged while deliberately switching its upstream.
    async fn relay(
        State((http, target)): State<(reqwest::Client, watch::Receiver<String>)>,
        request: Request,
    ) -> Result<Response, StatusCode> {
        let target = target.borrow().clone();
        let (mut parts, body) = request.into_parts();
        parts.headers.remove(header::HOST);
        parts.headers.remove(header::TRANSFER_ENCODING);
        let body = axum::body::to_bytes(body, 16_384)
            .await
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        let upstream = http
            .request(parts.method, target)
            .headers(parts.headers)
            .body(body)
            .send()
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY)?;
        let mut response = Response::builder().status(upstream.status());
        *response.headers_mut().unwrap() = upstream.headers().clone();
        response
            .headers_mut()
            .unwrap()
            .remove(header::TRANSFER_ENCODING);
        let body = upstream
            .bytes()
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY)?;
        response
            .body(Body::from(body))
            .map_err(|_| StatusCode::BAD_GATEWAY)
    }

    let db = [
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
    ];
    let first = mcp_process::Server::start(&db)?;
    let second = mcp_process::Server::start(&db)?;
    let (switch, target) = watch::channel(first.url.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/mcp", listener.local_addr()?);
    let app = Router::new()
        .fallback(relay)
        .with_state((reqwest::Client::builder().no_proxy().build()?, target));
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let client = ()
            .serve(StreamableHttpClientTransport::from_config(
                StreamableHttpClientTransportConfig::with_uri(url).auth_header("fixture-alice"),
            ))
            .await?;
        let params = || {
            CallToolRequestParams::new("probe").with_arguments(
                serde_json::json!({"delay_ms": 0})
                    .as_object()
                    .unwrap()
                    .clone(),
            )
        };
        let before = client
            .call_tool(params())
            .await?
            .structured_content
            .unwrap();
        switch.send(second.url.clone())?;
        let after = client
            .call_tool(params())
            .await?
            .structured_content
            .unwrap();
        assert_ne!(
            before["pid"].as_u64().unwrap(),
            after["pid"].as_u64().unwrap()
        );
        assert_eq!(after["identity"], "alice");
        assert_eq!(after["value"], 42);
        client.cancel().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    })
    .await??;
    server.abort();
    Ok(())
}
