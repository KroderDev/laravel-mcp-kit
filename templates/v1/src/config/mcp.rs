use laravel::{axum::http::uri::Authority, config::Section};
use std::{io, net::SocketAddr, time::Duration};

use crate::mcp::auth;

#[derive(Clone, Debug, Section)]
pub(crate) struct Mcp {
    #[env("MCP_BIND")]
    bind: Option<String>,
    #[env("MCP_ALLOW_REMOTE")]
    allow_remote: Option<String>,
    #[env("MCP_ALLOWED_HOSTS")]
    allowed_hosts: Option<String>,
    #[env("MCP_ALLOWED_ORIGINS")]
    allowed_origins: Option<String>,
    #[env("MCP_MAX_CONCURRENT_REQUESTS")]
    max_concurrent: Option<String>,
    #[env("MCP_MAX_CONCURRENT_TOOLS")]
    max_tools: Option<String>,
    #[env("MCP_MAX_REQUEST_BODY_BYTES")]
    max_body_bytes: Option<String>,
    #[env("MCP_REQUEST_TIMEOUT_MS")]
    request_timeout_ms: Option<String>,
    #[env("MCP_TOOL_TIMEOUT_MS")]
    tool_timeout_ms: Option<String>,
    #[env("MCP_SHUTDOWN_TIMEOUT_MS")]
    shutdown_timeout_ms: Option<String>,
}

pub(crate) struct Settings {
    pub bind: SocketAddr,
    pub allowed_hosts: Vec<String>,
    pub allowed_origins: Vec<String>,
    pub max_concurrent: usize,
    pub max_tools: u32,
    pub max_body_bytes: usize,
    pub request_timeout: Duration,
    pub tool_timeout: Duration,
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
        let allow_remote = match self.allow_remote.as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            _ => return Err(invalid("MCP_ALLOW_REMOTE must be true or false")),
        };
        if !bind.ip().is_loopback()
            && !(allow_remote && auth::ENABLED && self.allowed_hosts.is_some())
        {
            return Err(invalid(
                "non-loopback MCP_BIND requires application authentication enabled in src/mcp/auth.rs, MCP_ALLOW_REMOTE=true and MCP_ALLOWED_HOSTS",
            ));
        }
        let allowed_hosts = allowlist(
            self.allowed_hosts
                .as_deref()
                .unwrap_or("localhost,127.0.0.1,[::1]"),
            |entry| authority(entry).is_some(),
            "MCP_ALLOWED_HOSTS must be a comma-separated list of hosts or host:port authorities",
        )?;
        let allowed_origins = match self.allowed_origins.as_deref() {
            None => Vec::new(),
            Some(raw) => allowlist(
                raw,
                |entry| {
                    entry.split_once("://").is_some_and(|(scheme, host)| {
                        matches!(scheme, "http" | "https")
                            && authority(host).and_then(|a| a.port_u16()).is_some()
                    })
                },
                "MCP_ALLOWED_ORIGINS must list http(s) origins with explicit ports",
            )?,
        };
        let request_timeout = bounded(
            self.request_timeout_ms.as_deref(),
            15_000,
            300_000,
            "MCP_REQUEST_TIMEOUT_MS must be in 1..=300000",
        )?;
        Ok(Settings {
            bind,
            allowed_hosts,
            allowed_origins,
            max_concurrent: bounded(
                self.max_concurrent.as_deref(),
                32,
                1024,
                "MCP_MAX_CONCURRENT_REQUESTS must be in 1..=1024",
            )? as usize,
            max_tools: bounded(
                self.max_tools.as_deref(),
                16,
                1024,
                "MCP_MAX_CONCURRENT_TOOLS must be in 1..=1024",
            )? as u32,
            max_body_bytes: bounded(
                self.max_body_bytes.as_deref(),
                1_048_576,
                16_777_216,
                "MCP_MAX_REQUEST_BODY_BYTES must be in 1..=16777216",
            )? as usize,
            request_timeout: Duration::from_millis(request_timeout),
            tool_timeout: Duration::from_millis(bounded(
                self.tool_timeout_ms.as_deref(),
                request_timeout,
                300_000,
                "MCP_TOOL_TIMEOUT_MS must be in 1..=300000",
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

fn authority(value: &str) -> Option<Authority> {
    let authority = value.parse::<Authority>().ok()?;
    let host = authority.host();
    let valid_host = host.parse::<std::net::IpAddr>().is_ok()
        || host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .is_some_and(|host| host.parse::<std::net::Ipv6Addr>().is_ok())
        || (!host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')));
    (valid_host
        && value.starts_with(host)
        && (value == host || authority.port_u16().is_some_and(|port| port != 0)))
    .then_some(authority)
}

fn allowlist(
    raw: &str,
    valid: impl Fn(&str) -> bool,
    message: &'static str,
) -> io::Result<Vec<String>> {
    raw.split(',')
        .map(str::trim)
        .map(|entry| {
            if valid(entry) {
                Ok(entry.to_owned())
            } else {
                Err(invalid(message))
            }
        })
        .collect()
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
