# kotlin-lab-cli
An advanced Kotlin compiler playground

## Layout

| Path | What | Open in |
|---|---|---|
| `klab-cli/` | Rust CLI/TUI (`klab`), Cargo | RustRover |
| `klab-daemon/` | Kotlin/JVM compiler worker daemon, Gradle | IntelliJ IDEA |
| `docs/` | Design docs ([klab-research.md](docs/klab-research.md)) | — |
| `proto/` | Shared Protocol Buffers protocol definitions (`daemon.proto`) | — |
| `.junie/` | Shared Junie config; `klab-cli/.junie` and `klab-daemon/.junie` are symlinks to it | — |

The repo root can also be opened as a lightweight workspace for cross-cutting work.

> On Windows, enable Developer Mode / `git config core.symlinks true` before cloning so the `.junie` symlinks are checked out as links.
