#[cfg(not(windows))]
#[tokio::test]
async fn off_windows_the_service_commands_fail() {
    use super::super::args::ServiceCommand;
    let sid = "S-1-5-21-1-2-3-1001".to_string();
    for command in [ServiceCommand::Run, ServiceCommand::Install { user: sid }] {
        let err = super::run_command(command).await.unwrap_err();
        assert!(err.to_string().contains("only on Windows"));
    }
}
