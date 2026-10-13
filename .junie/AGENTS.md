# kotlin-lab-cli (klab)

A local Kotlin/JS compiler lab: a Rust TUI/CLI (`klab`) that talks to a small JVM worker daemon.
The design lives in `docs/klab-research.md` (Markdown version of `docs/klab-research.html`).

## Repository layout

This `.junie/` folder is shared. `klab-app/.junie` and `klab-daemon/.junie` are symlinks to it.
The Junie project root can be the **repo root**, **`klab-app/`** or **`klab-daemon/`**, depending on where
Junie or the IDE was opened. Check which one you're in before using relative paths.

| Path | What | IDE |
|---|---|---|
| `klab-app/` | Rust app, binary `klab` (Cargo) | RustRover |
| `klab-daemon/` | Kotlin/JVM worker daemon (Gradle, JDK 21) | IntelliJ IDEA |
| `docs/` | Shared design docs | — |

From a subproject root, the other side is at `../klab-app`, `../klab-daemon` or `../docs`. These paths are
not indexed there, so use the repo root for tasks that touch both sides (e.g. the worker protocol).

## Rust app (`klab-app/`)

The repo root has a virtual Cargo workspace (`Cargo.toml`, members: `klab-app`). `target/` and `Cargo.lock`
live at the repo root, not in `klab-app/`.

Run these from `klab-app/` (or from the repo root with `-p klab`, e.g. `cargo test -p klab`):
- Build: `cargo build`
- Test: `cargo test`
- Lint/format: `cargo clippy --all-targets` and `cargo fmt`

## Kotlin daemon (`klab-daemon/`)

The repo root `settings.gradle.kts` includes it as a composite build (`includeBuild("klab-daemon")`) for IDE
import only. There is no Gradle wrapper at the root, so run these from `klab-daemon/`:
- Build: `./gradlew build`
- Test: `./gradlew test`
- Run: `./gradlew run`

Package root: `dev.klab.daemon`. Tests use `kotlin("test")` on JUnit Platform.

## Rules for both

- Keep changes scoped to one subproject unless the task is explicitly cross-cutting.
- If you change the CLI↔daemon protocol, update both sides and `docs/` together.
