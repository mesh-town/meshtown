//! The service loop on macOS.

pub(crate) async fn run() -> anyhow::Result<()> {
    anyhow::bail!(crate::tunnel::service::command::ONLY_WINDOWS)
}
