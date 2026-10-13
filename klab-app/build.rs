fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc_path = protoc_bin_vendored::protoc_bin_path()?;
    // SAFETY: In build.rs before any threads are spawned, setting PROTOC env var is safe.
    unsafe {
        std::env::set_var("PROTOC", protoc_path);
    }

    tonic_build::configure().compile_protos(&["../proto/daemon.proto"], &["../proto"])?;

    println!("cargo:rerun-if-changed=../proto/daemon.proto");
    Ok(())
}
