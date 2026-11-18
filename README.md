# kotlin-lab-cli

[![CI](https://github.com/seclerp/kotlin-lab-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/seclerp/kotlin-lab-cli/actions/workflows/ci.yml)

An advanced Kotlin compiler playground

## Usage

```
klab                  # open the workbench
klab --port PORT      # same, with a fixed klab-daemon port (also KLAB_DAEMON_PORT)
klab --headless       # reserved for a future headless server mode for UI agents; not implemented yet
```

From a checkout: `cargo run -p klab-desktop`.

## Layout

| Path | What | Open in |
|---|---|---|
| `klab-desktop/`, `klab-ui/`, `klab-core/` | Rust app (`klab` binary in `klab-desktop`), Cargo workspace at the repo root | RustRover |
| `klab-daemon/` | Kotlin/JVM compiler worker daemon, Gradle | IntelliJ IDEA |
| `docs/` | Design docs ([klab-research.md](docs/klab-research.md)) | — |
| `proto/` | Shared Protocol Buffers protocol definitions (`daemon.proto`) | — |

The repo root can also be opened as a lightweight workspace for cross-cutting work.

> On Windows, enable Developer Mode / `git config core.symlinks true` before cloning so the `.junie` symlinks are checked out as links.

## The gpui-kit fork (submodule)

`third_party/gpui-kit` is a submodule: a fork of [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) on the `kbox` branch (which is usually a branch from a latest stable tag). The Cargo workspace consumes it as a path dependency.

**Checkout** — either of:

```
git clone --recurse-submodules <repo-url>
git clone <repo-url> && cd kotlin-lab-cli && git submodule update --init --recursive
```

**Making changes to the fork**:

1. Edit inside `third_party/gpui-kit` — `cargo build`/`test` picks changes up automatically.
2. To keep a change: commit and push *inside the submodule* (branch `kbox`), then commit the resulting submodule pointer bump in this repo.

Don't remove `exclude = ["third_party"]` from the root `Cargo.toml`; the fork brings its own Cargo workspace, and without the exclude cargo attaches its crates to klab's workspace and fails to resolve their `gpui` workspace dependency.

## CI/CD & Development

Continuous integration automatically runs on all pushes and pull requests to `main`:
- **Gradle Wrapper Validation**: Verifies wrapper JAR checksum integrity.
- **Daemon Build & Test**: Compiles Kotlin daemon and executes JUnit tests (`cd klab-daemon && ./gradlew check installDist`).
- **Rust Code Quality**: Enforces formatting (`cargo fmt --all -- --check`) and strict Clippy lints (`cargo clippy --workspace --all-targets --all-features -- -D warnings`).
- **Integration Tests**: Executes Rust workspace test suite and live daemon lifecycle gRPC integration test (`cargo test --workspace`).
- **Security Audit**: Scans dependencies for known vulnerabilities (`cargo-audit`).

## Releases & Packaging

Automated multi-platform release archives are built on Git version tags (`v*.*.*`) for:
- Linux x86_64 (`x86_64-unknown-linux-gnu`)
- macOS Apple Silicon (`aarch64-apple-darwin`)
- macOS Intel (`x86_64-apple-darwin`)
- Windows x86_64 (`x86_64-pc-windows-msvc`)

Each release bundle contains the standalone `klab` executable, the pre-built `klab-daemon` distribution (`daemon/`), `README.md`, and `LICENSE`.
