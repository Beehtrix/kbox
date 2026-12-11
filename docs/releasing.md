# Releasing

Releases are made with [cargo-release](https://github.com/crate-ci/cargo-release), run from `kbox-desktop/`. Pushing a `v*.*.*` tag starts the release workflow (`.github/workflows/release.yml`), which builds all targets and publishes the GitHub release.

## Making a release

Before releasing:

- Be on `main` with a clean tree. cargo-release refuses modified or untracked files.
- Summarize the changes since the last release under `## [Unreleased]` in `CHANGELOG.md`. These bullets become the release notes. `cargo release changes` lists the commits since the last tag.

```
cd kbox-desktop
cargo release <version> --execute --no-confirm
```

Drop `--execute` for a dry run. With it, cargo-release:

1. Inserts `## [<version>] - <date>` below `## [Unreleased]` in `CHANGELOG.md`.
2. Bumps `version` in the root `Cargo.toml`; all crates inherit it through `version.workspace = true`. `Cargo.lock` is updated. This is a no-op when the version does not change, as in the first release: `cargo release 0.1.0` commits only the changelog heading.
3. Creates one commit, `misc: Release v<version>`.
4. Tags it `v<version>`.
5. Pushes `main` and the tag to `origin`. The tag push starts the release workflow.

## The two `release.toml` files

The root `release.toml` holds the shared settings: `allow-branch`, `shared-version`, `consolidate-commits`, `publish = false` (no crates.io), `tag = false`, and the release commit message. `kbox-desktop/release.toml` overrides them for the binary crate: it enables the tag named `v{{version}}` and the `CHANGELOG.md` rewrite. cargo-release merges both files when run from `kbox-desktop/`, which is why releases start there. Only the desktop crate is tagged, so the whole workspace releases under one tag.

## Changelog rules

The workflow takes the release notes from `CHANGELOG.md` and fails the build unless there is exactly one `## [<version>] - YYYY-MM-DD` heading with content. Don't write this heading by hand; cargo-release inserts it with the current date. Collect notes under `## [Unreleased]` between releases.

## The release workflow

Runs on a `v*.*.*` tag push, or manually via `workflow_dispatch` (builds every target, uploads nothing). Four targets:

| OS | Target | Artifact |
|---|---|---|
| Ubuntu | `x86_64-unknown-linux-gnu` | `tar.gz`: binary and session-runner dist |
| macOS 15 | `aarch64-apple-darwin` | `zip`: `kbox.app` from `scripts/bundle-macos.sh` |
| macOS 15 (Intel) | `x86_64-apple-darwin` | `zip`: `kbox.app` |
| Windows | `x86_64-pc-windows-msvc` | `zip`: binary and session-runner dist |

Each target runs `./gradlew installDist`, builds `kbox` with `cargo build --release --locked -p kbox-desktop`, packages the result, and uploads it to the GitHub release with the extracted notes.
