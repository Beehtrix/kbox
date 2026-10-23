use klab_core::compiler::{CompileRequest, CompilerExecutor};
use klab_core::CompileResponse;
use crate::connection::{DaemonConnection};
use crate::error::DaemonError;
use crate::process::DaemonProcess;
use crate::proto;

pub struct DaemonService {
    connection: DaemonConnection,
    process: DaemonProcess,
}

impl DaemonService {
    pub async fn start_new(port: u16) -> Result<Self, DaemonError> {
        let process = DaemonProcess::spawn(port).await?;
        let connection = DaemonConnection::connect(port).await?;
        Ok(Self { process, connection })
    }
}

impl CompilerExecutor for DaemonService {
    async fn compile(self: &mut Self, request: CompileRequest) -> Result<CompileResponse, String> {
        let proto_request = proto::CompileRequest::from(request);
        self.connection.client
            .compile(proto_request)
            .await
            .map(|response| response.get_ref().clone())
            .map(CompileResponse::from)
            .map_err(DaemonError::from)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klab_core::Compiler;

    #[tokio::test]
    async fn test_compile_maps_daemon_error_through_executor() {
        let test_port = 50153;

        let process = DaemonProcess::spawn(test_port)
            .await
            .expect("Failed to spawn daemon");
        let connection = DaemonConnection::connect(process.port as i32)
            .await
            .expect("Failed to connect to daemon");
        let mut service = DaemonService::new(process, connection);

        // Domain request without a compiler version: the daemon rejects it with InvalidArgument
        let result = service
            .compile(CompileRequest {
                compiler: Compiler::KtToJsKlib,
                compiler_version: None,
                args: vec![],
                cwd: ".".to_string(),
                inputs: vec![],
                output_dir: String::new(),
            })
            .await;

        let error = result.expect_err("Expected an error for a request without compiler version");
        assert!(
            error.contains("from_sources must be specified"),
            "unexpected error: {error}"
        );
    }
}