use klab::daemon::DaemonManager;
use klab::proto::{CompileRequest, LogsRequest};
use std::time::Duration;

#[tokio::test]
async fn test_daemon_connect_or_spawn() {
    let test_port = 50151;

    // Connect or auto-spawn daemon on custom test port
    let mut client = DaemonManager::connect_or_spawn(Some(test_port))
        .await
        .expect("Failed to connect or spawn daemon");

    // Verify port is open
    assert!(
        DaemonManager::is_port_open(test_port, Duration::from_millis(100)),
        "Daemon port {} should be actively listening",
        test_port
    );

    // Verify logs stream works
    let logs_response = client.subscribe_logs(LogsRequest {}).await;
    assert!(
        logs_response.is_ok(),
        "subscribe_logs should succeed: {:?}",
        logs_response
    );

    // Verify gRPC communication responds with expected validation error on empty request
    let compile_response = client
        .compile(CompileRequest {
            compiler: None,
            args: vec![],
            cwd: ".".to_string(),
        })
        .await;

    match compile_response {
        Err(status) => {
            assert_eq!(status.code(), tonic::Code::InvalidArgument);
            assert!(
                status
                    .message()
                    .contains("sources_folder must be specified")
            );
        }
        Ok(_) => panic!("Expected InvalidArgument error for empty compiler request"),
    }
}
