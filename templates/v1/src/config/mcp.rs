use laravel::config::Section;
use std::{io, net::SocketAddr, time::Duration};

#[derive(Clone, Debug, Section)]
pub(crate) struct Mcp {
    #[env("MCP_BIND")]
    bind: Option<String>,
    #[env("MCP_MAX_CONCURRENT_REQUESTS")]
    max_concurrent: Option<String>,
    #[env("MCP_REQUEST_TIMEOUT_MS")]
    request_timeout_ms: Option<String>,
    #[env("MCP_SHUTDOWN_TIMEOUT_MS")]
    shutdown_timeout_ms: Option<String>,
}

pub(crate) struct Settings {
    pub bind: SocketAddr,
    pub max_concurrent: usize,
    pub request_timeout: Duration,
    pub shutdown_timeout: Duration,
}

impl Mcp {
    pub fn settings(&self) -> io::Result<Settings> {
        let bind: SocketAddr = self
            .bind
            .as_deref()
            .unwrap_or("127.0.0.1:8081")
            .parse()
            .map_err(|_| invalid("MCP_BIND must be an IP address and port"))?;
        if !bind.ip().is_loopback() {
            return Err(invalid("MCP_BIND must be loopback; configure application-specific authentication before exposing MCP"));
        }
        Ok(Settings {
            bind,
            max_concurrent: bounded(
                self.max_concurrent.as_deref(),
                32,
                1024,
                "MCP_MAX_CONCURRENT_REQUESTS must be in 1..=1024",
            )? as usize,
            request_timeout: Duration::from_millis(bounded(
                self.request_timeout_ms.as_deref(),
                15_000,
                300_000,
                "MCP_REQUEST_TIMEOUT_MS must be in 1..=300000",
            )?),
            shutdown_timeout: Duration::from_millis(bounded(
                self.shutdown_timeout_ms.as_deref(),
                5_000,
                60_000,
                "MCP_SHUTDOWN_TIMEOUT_MS must be in 1..=60000",
            )?),
        })
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn bounded(raw: Option<&str>, default: u64, max: u64, message: &'static str) -> io::Result<u64> {
    match raw {
        None => Ok(default),
        Some(value) => value
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=max).contains(n))
            .ok_or_else(|| invalid(message)),
    }
}
