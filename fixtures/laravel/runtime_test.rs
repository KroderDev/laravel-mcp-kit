use std::time::Duration;

use reqwest::{Client, RequestBuilder, StatusCode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[path = "support/mcp_process.rs"]
mod mcp_process;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn client() -> Client {
    Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(8))
        .build()
        .unwrap()
}

fn post(http: &Client, url: &str) -> RequestBuilder {
    http.post(url)
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json")
}

fn tool(http: &Client, url: &str, delay_ms: u64, progress: bool) -> RequestBuilder {
    let mut params = serde_json::json!({"name": "probe", "arguments": {"delay_ms": delay_ms}});
    if progress {
        params["_meta"] = serde_json::json!({"progressToken": "fixture"});
    }
    post(http, url).bearer_auth("fixture-alice").body(
        serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": params,
        })
        .to_string(),
    )
}

#[tokio::test]
async fn remote_requires_verified_identity_and_enforces_http_boundaries() -> TestResult {
    let mut server = mcp_process::Server::start(&[
        ("MCP_BIND", "0.0.0.0:0"),
        ("MCP_ALLOW_REMOTE", "true"),
        ("MCP_ALLOWED_HOSTS", "127.0.0.1"),
        ("MCP_ALLOWED_ORIGINS", "https://console.invalid:443"),
        ("MCP_MAX_REQUEST_BODY_BYTES", "512"),
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
    ])?;
    let url = server.url.replace("0.0.0.0:", "127.0.0.1:");
    let http = client();
    for path in ["healthz", "readyz"] {
        assert_eq!(
            http.get(url.replace("/mcp", &format!("/{path}")))
                .send()
                .await?
                .status(),
            StatusCode::NO_CONTENT
        );
    }
    let missing = post(&http, &url).send().await?;
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(missing.headers()["www-authenticate"], "Bearer");
    assert_eq!(
        post(&http, &url)
            .bearer_auth("fixture-invalid")
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        tool(&http, &url, 0, false)
            .header("host", "outside.invalid")
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        tool(&http, &url, 0, false)
            .header("origin", "https://console.invalid:444")
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert!(
        tool(&http, &url, 0, false)
            .header("origin", "https://console.invalid")
            .send()
            .await?
            .text()
            .await?
            .contains("alice")
    );
    assert_eq!(
        post(&http, &url)
            .bearer_auth("fixture-alice")
            .body("x".repeat(513))
            .send()
            .await?
            .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}

#[tokio::test]
async fn slow_body_saturates_http_admission_and_times_out() -> TestResult {
    let mut server = mcp_process::Server::start(&[
        ("MCP_MAX_CONCURRENT_REQUESTS", "1"),
        ("MCP_REQUEST_TIMEOUT_MS", "1000"),
    ])?;
    let http = client();
    let host = server
        .url
        .trim_start_matches("http://")
        .trim_end_matches("/mcp");
    let mut slow = tokio::net::TcpStream::connect(host).await?;
    // Wait for the server to start reading the body before competing for the only slot.
    slow.write_all(format!("POST /mcp HTTP/1.1\r\nHost: {host}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\nAuthorization: Bearer fixture-alice\r\nContent-Length: 512\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n").as_bytes()).await?;
    let mut ready = [0; b"HTTP/1.1 100 Continue\r\n\r\n".len()];
    tokio::time::timeout(Duration::from_secs(3), slow.read_exact(&mut ready)).await??;
    assert_eq!(&ready, b"HTTP/1.1 100 Continue\r\n\r\n");
    slow.write_all(b"{").await?;
    assert_eq!(
        post(&http, &server.url).send().await?.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let mut response = [0; b"HTTP/1.1 504".len()];
    tokio::time::timeout(Duration::from_secs(3), slow.read_exact(&mut response)).await??;
    assert_eq!(&response, b"HTTP/1.1 504");
    assert_eq!(
        post(&http, &server.url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn tool_budget_survives_sse_headers_and_disconnect_releases_it() -> TestResult {
    let mut server = mcp_process::Server::start(&[
        ("MCP_MAX_CONCURRENT_REQUESTS", "1"),
        ("MCP_MAX_CONCURRENT_TOOLS", "1"),
        ("MCP_TOOL_TIMEOUT_MS", "10000"),
        ("MCP_SHUTDOWN_TIMEOUT_MS", "1000"),
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
    ])?;
    let http = client();
    let mut first = tool(&http, &server.url, 5000, true).send().await?;
    assert_eq!(first.status(), StatusCode::OK);
    assert!(
        first.headers()["content-type"]
            .to_str()?
            .starts_with("text/event-stream")
    );
    assert!(first.chunk().await?.is_some());
    let busy = tool(&http, &server.url, 0, false).send().await?;
    assert_eq!(busy.status(), StatusCode::OK);
    assert!(busy.text().await?.contains("MCP tool capacity exhausted"));
    drop(first);
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if tool(&http, &server.url, 0, false)
                .send()
                .await?
                .text()
                .await?
                .contains("alice")
            {
                return Ok::<_, reqwest::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await??;
    let active = tool(&http, &server.url, 5000, true).send().await?;
    assert_eq!(active.status(), StatusCode::OK);
    server.shutdown_with_signal("-INT", Duration::from_secs(3))?;
    drop(active);
    Ok(())
}

#[tokio::test]
async fn tool_deadline_applies_after_progress() -> TestResult {
    let mut server = mcp_process::Server::start(&[("MCP_TOOL_TIMEOUT_MS", "300")])?;
    let http = client();
    let response = tool(&http, &server.url, 5000, true).send().await?;
    assert_eq!(response.status(), StatusCode::OK);
    let text = tokio::time::timeout(Duration::from_secs(2), response.text()).await??;
    assert!(
        text.contains("notifications/progress") && text.contains("MCP tool deadline exceeded"),
        "{text}"
    );
    #[cfg(unix)]
    server.shutdown()?;
    Ok(())
}
