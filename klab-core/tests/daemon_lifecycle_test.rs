use klab_core::daemon::DaemonHandle;
use klab_core::proto::{CompileRequest, LogsRequest};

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
            compiler: 0,
            compiler_version: None,
            args: vec![],
            cwd: ".".to_string(),
            inputs: vec![],
            output_dir: String::new(),
        })
        .await;

    match compile_response {
        Err(status) => {
            assert_eq!(status.code(), tonic::Code::InvalidArgument);
            assert!(status.message().contains("from_sources must be specified"));
        }
        Ok(_) => panic!("Expected InvalidArgument error for empty compiler request"),
    }
}
