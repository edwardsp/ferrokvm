use clap::Parser;
use ferrokvm::{config::Config, service::Service};
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ferrokvm=info".into()),
        )
        .init();
    let config = Config::parse();
    config.validate()?;
    if config.list_devices {
        #[cfg(feature = "hardware")]
        return ferrokvm::hardware::discover(&config);
        #[cfg(not(feature = "hardware"))]
        anyhow::bail!("rebuild with --features hardware for discovery");
    }
    let server_only = config.server_only;
    let headless = config.headless;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let service = runtime.block_on(Service::start(config))?;
    let state = service.state.clone();
    let task = runtime.spawn(service.wait());
    let desktop_result: anyhow::Result<()> = if server_only {
        Ok(())
    } else {
        #[cfg(feature = "desktop")]
        {
            ferrokvm::desktop::run(state.clone(), runtime.handle().clone(), headless)
        }
        #[cfg(not(feature = "desktop"))]
        {
            let _headless = headless;
            anyhow::bail!("desktop feature is disabled")
        }
    };
    if !server_only {
        state.shutdown.cancel();
    }
    let service_result = runtime.block_on(task);
    runtime.shutdown_timeout(Duration::from_secs(2));
    desktop_result?;
    service_result??;
    Ok(())
}
