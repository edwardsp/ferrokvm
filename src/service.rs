use crate::{
    config::{Backend, Config},
    frame, jiggler, remote,
    state::AppState,
    worker::{self, MockTransport},
};
use std::{net::SocketAddr, time::Duration};
use tokio::task::JoinSet;

pub struct Service {
    pub state: AppState,
    pub address: Option<SocketAddr>,
    tasks: JoinSet<anyhow::Result<()>>,
}

impl Service {
    pub async fn start(config: Config) -> anyhow::Result<Self> {
        config.validate()?;
        anyhow::ensure!(
            config.backend != Backend::Select,
            "select devices before starting services"
        );
        let listener = config
            .server_only
            .then(|| remote::bind(config.port))
            .transpose()?;
        let address = listener
            .as_ref()
            .map(std::net::TcpListener::local_addr)
            .transpose()?;
        let (state, commands) = AppState::new(match config.backend {
            Backend::Select => {
                return Err(anyhow::anyhow!("select devices before starting services"))
            }
            Backend::Mock => "mock",
            Backend::Hardware => "hardware",
        });
        let mut tasks = JoinSet::new();
        tasks.spawn(jiggler::run(
            state.clone(),
            Duration::from_secs(config.jiggler_interval),
        ));
        match config.backend {
            Backend::Select => anyhow::bail!("select devices before starting services"),
            Backend::Mock => {
                tasks.spawn(worker::run(MockTransport, commands, state.clone()));
                tasks.spawn(frame::mock_frames(
                    state.frames.clone(),
                    state.shutdown.clone(),
                ));
            }
            Backend::Hardware => {
                #[cfg(feature = "hardware")]
                {
                    let transport = crate::hardware::SerialTransport::open(&config)?;
                    tasks.spawn(worker::run(transport, commands, state.clone()));
                    let capture_state = state.clone();
                    tasks.spawn_blocking(move || crate::hardware::capture(&config, &capture_state));
                }
                #[cfg(not(feature = "hardware"))]
                anyhow::bail!("hardware feature is disabled");
            }
        }
        if let Some(listener) = listener {
            tasks.spawn(remote::serve(
                listener,
                state.clone(),
                state.shutdown.clone(),
            ));
        }
        tracing::info!(?address, backend = state.backend, "ferrokvm started");
        Ok(Self {
            state,
            address,
            tasks,
        })
    }

    pub async fn wait(mut self) -> anyhow::Result<()> {
        let result = tokio::select! {
            () = self.state.shutdown.cancelled() => Ok(()),
            signal = shutdown_signal() => signal,
            result = self.tasks.join_next() => match result {
                Some(Ok(Ok(()))) if self.state.shutdown.is_cancelled() => Ok(()),
                Some(Ok(Ok(()))) => Err(anyhow::anyhow!("a service stopped unexpectedly")),
                Some(Ok(Err(error))) => Err(error),
                Some(Err(error)) => Err(error.into()),
                None => Ok(()),
            },
        };
        self.state.shutdown.cancel();
        let drain = async {
            let mut first_error = None;
            while let Some(joined) = self.tasks.join_next().await {
                let outcome = joined
                    .map_err(anyhow::Error::from)
                    .and_then(|result| result);
                if let Err(error) = outcome {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
            match first_error {
                Some(error) => Err(error),
                None => Ok(()),
            }
        };
        let drained = match tokio::time::timeout(Duration::from_secs(15), drain).await {
            Ok(result) => result,
            Err(error) => Err(anyhow::anyhow!(
                "shutdown timed out (a native capture driver may be blocked): {error}"
            )),
        };
        result.and(drained)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.state.shutdown.cancel();
    }
}

async fn shutdown_signal() -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result?,
            _ = terminate.recv() => (),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[tokio::test]
    async fn selection_backend_cannot_start_device_services() {
        let config = Config::parse_from(["ferrokvm"]);
        assert!(Service::start(config).await.is_err());
    }

    #[tokio::test]
    async fn shutdown_drains_cleanup_even_when_another_task_fails() {
        let (state, _commands) = AppState::new("mock");
        let mut tasks = JoinSet::new();
        let (cleanup_sent, cleanup_received) = tokio::sync::oneshot::channel();
        tasks.spawn(async { anyhow::bail!("test failure") });
        let stop = state.shutdown.clone();
        tasks.spawn(async move {
            stop.cancelled().await;
            tokio::task::yield_now().await;
            cleanup_sent.send(()).unwrap();
            Ok(())
        });
        let service = Service {
            state,
            address: None,
            tasks,
        };
        assert!(service.wait().await.is_err());
        assert!(cleanup_received.await.is_ok());
    }
}
