<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="icons/kbox-wordmark-dark.svg">
    <img src="icons/kbox-wordmark.svg" width="288" alt="kbox">
  </picture>
</p>

<p align="center"><code>kbox</code> is a desktop workbench for Kotlin compiler development.</p>
<p align="center">
  <a href="https://github.com/seclerp/kbox/actions/workflows/ci.yml"><img src="https://github.com/seclerp/kbox/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

<p align="center"><img src="img/showcase.png" width="1100" alt="The kbox workbench with Kotlin source, compiler options, generated JavaScript, and program output"></p>

## Features

- Edit snippets with more than one file or module using `// FILE:` and `// MODULE:` from the Kotlin compiler test format.
- Switch between downloaded Kotlin compiler releases and a [local compiler build](#environment).
- Set compiler arguments. Flag suggestions come from the selected compiler.
- Read compiler diagnostics and browse JavaScript, Wasm, KLibs, and source files in the output tree.
- Run the compiled program with Node.js, for both JS and Wasm targets.

> [!NOTE]
> Supported targets: Kotlin/JS, Kotlin/Wasm (JS), and Kotlin/Wasm (WASI). See [Limitations](#limitations) for the supported compiler versions.

## Installation

kbox needs Java 21 to run its Kotlin compiler runner. Node.js is optional and only needed to run compiled programs (JS and Wasm).

### macOS

```
brew install seclerp/tap/kbox
```

Install Java 21 with `brew install openjdk@21` if you don't have it.

To update to the latest release:

```
brew update
brew upgrade seclerp/tap/kbox
```

### Windows

```
winget install seclerp.kbox
```

Open a new terminal after the install so `kbox` is on your `PATH`.

To update to the latest release:

```
winget upgrade seclerp.kbox
```

### Linux

Use the pre-built x86_64 binaries from [GitHub Releases](https://github.com/seclerp/kbox/releases). See [Raw binaries](#raw-binaries) below.

### Raw binaries

Every [GitHub Release](https://github.com/seclerp/kbox/releases) has pre-built archives for Linux x86_64, macOS (Apple Silicon and Intel), and Windows x86_64:

- **macOS**: unzip and drag `kbox.app` to `/Applications`. The app is not notarized, so the first launch needs a right-click → **Open** (or run `xattr -dr com.apple.quarantine /Applications/kbox.app` once).
- **Windows**: extract and run `kbox.exe`.
- **Linux**: extract and run `./kbox`.

## Usage

### Running `kbox`

Simply execute `kbox`:

```
kbox
```

Or, if you have a local Kotlin repo with `dist/` built via `./gradlew dist`:

```
kbox --kotlinc-sources /path/to/kotlin
```

This adds a `local` compiler to the compiler list.

### Writing snippets

Snippets use the directive format from the Kotlin compiler test data, so one editor buffer can hold multiple files and modules. A single file needs no directives:

```kotlin
fun main() {
    println("Hello")
}
```

Use `// FILE:` to split the snippet into two files in the same module. Files in one module see each other:

```kotlin
// FILE: Greeting.kt
fun greeting() = "Hello"

// FILE: main.kt
fun main() {
    println(greeting())
}
```

Use `// MODULE:` to put the files in separate modules. `app(library)` means `app` depends on `library`:

```kotlin
// MODULE: library
// FILE: Greeting.kt
fun greeting() = "Hello"

// MODULE: app(library)
// FILE: main.kt
fun main() {
    println(greeting())
}
```

### Compiling and executing

In the toolbar, select a target, a released compiler or a [local build from your Kotlin checkout](#environment), then:

- **Compile**: builds the snippet without running it.
- **Compile and Run**: builds and runs the program; the console shows stdout, stderr, and the exit status. All three examples above print `Hello`.
- **Settings gear**: opens the compiler arguments popover: one editor per pipeline stage of the selected target. Flag suggestions come from the selected compiler.

### Output

The **Outputs** panel shows a tree of the files the compiler wrote to the run's output directory:

- `sources/`: the snippet's source files, split per `// FILE:` and `// MODULE:`. They are the sources that were fed to the compiler.
- `build/klib/`: one `<module>.klib` per module, produced by the KLIB (first) stage.
- `build/js/` (JS target): generated JavaScript, produced by the codegen (second) stage. The entry file is `main.mjs` (or `main.js`).
- `build/wasm/` (Wasm targets): the `.wasm` binary and its JavaScript loader, produced by the codegen (second) stage. The entry file is `main.mjs` (or `main.js`).

The Log panel lists logs and diagnostics, also includes the output directory path. The Run panel includes the program output, when applicable.

## Limitations

Currently, only such compilation targets are supported:

| Target | Version range | Notes |
|---|---|---|
| JS | 2.0.0+ | |
| Wasm-JS | 2.4.0+ | Earlier compiler distributions don't ship `kotlin-stdlib-wasm-js.klib` |
| Wasm-Wasi | 2.4.20+ | Earlier compiler distributions don't ship `kotlin-stdlib-wasm-wasi.klib` |

The Kotlin standard library is always bundled, including for the JVM target. There is currently no way to opt out.

> [!WARNING]
> kbox has no security layer or sandboxing, so you're responsible for reviewing code snippets before compiling and running them. kbox does basic input validation but can't guarantee that an arbitrary code snippet executes safely.

## Environment

kbox uses Java 21 to start its bundled Kotlin compiler runner. Node.js is needed only when running compiled programs (JS and Wasm); by default kbox looks for `node` on `PATH`.

- `KBOX_NODE`: Path to the Node.js executable.
- `KBOX_COMPILERS_DIR`: Directory for downloaded compiler releases. Defaults to kbox's user data directory.
- `KBOX_SESSION_RUNNER_BIN`: Path to a custom compiler runner executable. `KBOX_SESSION_RUNNER_PATH` is an alias.
- `KOTLINC_SOURCES`: Path to a Kotlin checkout with a built compiler distribution in `dist/`. kbox adds the local build to the version selector and selects it at startup. `--kotlinc-sources /path/to/kotlin` overrides the environment variable.

## Logs and diagnostics

kbox writes two log files to its user data directory (`~/.cache/kbox` on Linux and macOS, `%USERPROFILE%\.cache\kbox` on Windows):

- `kbox.log` — kbox itself: startup, recoverable failures (missing compilers, failed saves), and panic messages.
- `session-runner.log` — output of the Kotlin compiler runner process.

When reporting a bug, please attach both log files and add:

- the kbox version, printed by `kbox --version`,
- what you did, what you expected, and what happened instead,
- the snippet and the compiler version, if the problem is a compile or run failure.

Related environment variables: `KBOX_LOG` and `KBOX_SESSION_RUNNER_LOG` move the log files elsewhere, and `RUST_LOG` raises kbox's own verbosity (`info` by default; accepts `error`, `warn`, `info`, `debug`, `trace`).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for build instructions, development checks, and the repository layout. Report bugs or request features through [GitHub Issues](https://github.com/seclerp/kbox/issues).

## License

kbox is licensed under the [MIT License](LICENSE).
