use std::{
    io::{self, BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

#[cfg(unix)]
use std::time::Instant;

pub struct Server {
    child: Child,
    pub url: String,
}

impl Server {
    pub fn start(env: &[(&str, &str)]) -> io::Result<Self> {
        // Laravel enables reqwest's rustls-no-provider mode, even for HTTP tests.
        #[allow(deprecated)] // Ring is sufficient for this loopback HTTP test client.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let child = Command::new(env!("CARGO_BIN_EXE_laravel-rust-skeleton"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .arg("mcp:serve")
            .env("MCP_BIND", "127.0.0.1:0")
            .env("NO_COLOR", "1")
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut server = Self {
            child,
            url: String::new(),
        };
        let stdout = server.child.stdout.take().expect("piped stdout");
        let (send, recv) = mpsc::sync_channel(1);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(url) = line.strip_prefix("MCP listening on ") {
                    let _ = send.try_send(url.to_owned());
                }
            }
        });
        server.url = recv
            .recv_timeout(Duration::from_secs(15))
            .map_err(io::Error::other)?;
        Ok(server)
    }

    #[cfg(unix)]
    pub fn shutdown(&mut self) -> io::Result<()> {
        self.shutdown_with_signal("-TERM", Duration::from_secs(10))
    }

    #[cfg(unix)]
    pub fn shutdown_with_signal(&mut self, signal: &str, wait: Duration) -> io::Result<()> {
        let signal = Command::new("kill")
            .args([signal, &self.child.id().to_string()])
            .status()?;
        if !signal.success() {
            return Err(io::Error::other("could not signal MCP process"));
        }
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other(status.to_string()))
                };
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(io::Error::other("MCP process did not shut down"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
