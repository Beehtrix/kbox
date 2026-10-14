use klab::daemon::DaemonHandle;
use klab::proto::{CompileRequest, LogsRequest};

#[tokio::test]
async fn test_daemon_spawn() {
    let test_port = 50151;

    // Spawn daemon on custom test port
    let mut connection = DaemonHandle::spawn(Some(test_port))
        .await
        .expect("Failed to spawn daemon");

    // Verify logs stream works
    let logs_response = connection.client.subscribe_logs(LogsRequest {}).await;
    assert!(
        logs_response.is_ok(),
        "subscribe_logs should succeed: {:?}",
        logs_response
    );

    // Verify gRPC communication responds with expected validation error on empty request
    let compile_response = connection
        .client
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
