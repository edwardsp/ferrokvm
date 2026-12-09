//! Loopback remote-control server: the REST API attached to a running session.
//! It only reads captured frames and writes to the KVM device; it never injects
//! input into the local desktop.

use std::net::{Ipv4Addr, SocketAddr};

use anyhow::Context;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::{api, state::AppState};

/// Bind synchronously so an occupied port is reported before anything is spawned.
pub fn bind(port: u16) -> anyhow::Result<std::net::TcpListener> {
    let listener =
        std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).context("binding loopback API")?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

pub async fn serve(
    listener: std::net::TcpListener,
    state: AppState,
    stop: CancellationToken,
) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let address = listener.local_addr()?;
    tracing::info!(%address, "remote control listening");
    axum::serve(listener, api::router(state))
        .with_graceful_shutdown(stop.cancelled_owned())
        .await?;
    tracing::info!(%address, "remote control closed");
    Ok(())
}

pub struct RemoteControl {
    pub address: SocketAddr,
    stop: CancellationToken,
    task: JoinHandle<anyhow::Result<()>>,
}

impl RemoteControl {
    pub fn open(
        runtime: &tokio::runtime::Handle,
        state: &AppState,
        port: u16,
    ) -> anyhow::Result<Self> {
        let listener = bind(port)?;
        let address = listener.local_addr()?;
        let stop = state.shutdown.child_token();
        let task = runtime.spawn(serve(listener, state.clone(), stop.clone()));
        Ok(Self {
            address,
            stop,
            task,
        })
    }

    pub fn failure(&self) -> Option<String> {
        (self.task.is_finished() && !self.stop.is_cancelled())
            .then(|| "remote control stopped unexpectedly".into())
    }
}

impl Drop for RemoteControl {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn open_serves_session_status_and_drop_frees_the_port() {
        let (state, _commands) = AppState::new("mock");
        let remote = RemoteControl::open(&tokio::runtime::Handle::current(), &state, 0).unwrap();
        let address = remote.address;
        let response = tokio::task::spawn_blocking(move || {
            use std::io::{Read, Write};
            let mut stream = std::net::TcpStream::connect(address)?;
            stream.write_all(
                b"GET /api/v1/status HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )?;
            let mut response = String::new();
            stream.read_to_string(&mut response)?;
            std::io::Result::Ok(response)
        })
        .await
        .unwrap()
        .unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.contains("\"backend\":\"mock\""));

        assert!(bind(address.port()).is_err());
        drop(remote);
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while bind(address.port()).is_err() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
}
