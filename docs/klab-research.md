# klab: a local Kotlin/JS compiler lab

A TUI and CLI tool, written in Rust, that compiles Kotlin snippets with *your locally built* Kotlin/JS compiler (or any released Kotlin 2.0+ compiler) and shows the result: JS, source maps, IR lowering dumps, DCE reports and program output. It runs interactively for humans and non-interactively for agents.

> Status: research / design proposal · Based on the `kotlin-alpha` worktree.
>
> This is the Markdown version of [`klab-research.html`](klab-research.html). The HTML version contains interactive UI sketches (TUI mockups with clickable tabs, diagrams, highlighted code). Where a sketch can't be expressed in Markdown, this document links to the corresponding place in the HTML file.

## Contents

1. [TL;DR](#1-tldr)
2. [Problem & goals](#2-problem--goals)
3. [Constraints](#3-constraints)
4. [What the compiler already gives us](#4-what-the-compiler-already-gives-us)
5. [Local builds: dist / install output as a requirement](#5-local-builds-dist--install-output-as-a-requirement)
6. [Compiler providers & supported versions](#6-compiler-providers--supported-versions)
7. [Compile pipeline](#7-compile-pipeline)
8. [CLI surface & flags](#8-cli-surface--flags)
9. [Passthrough arguments](#9-passthrough-arguments)
10. [Snippet model & directives](#10-snippet-model--directives)
11. [UI sketches](#11-ui-sketches)
12. [Language intelligence](#12-language-intelligence)
13. [Agent / non-interactive mode](#13-agent--non-interactive-mode)
14. [Architecture](#14-architecture)
15. [Worker protocol](#15-worker-protocol)
16. [Tech stack](#16-tech-stack)
17. [Alternatives considered](#17-alternatives-considered)
18. [Prior art](#18-prior-art)
19. [Risks & mitigations](#19-risks--mitigations)
20. [Roadmap](#20-roadmap)
21. [Open questions](#21-open-questions)

---

## 1. TL;DR

**Verdict: feasible, and worth building.**

- **Portable and standalone: klab only reads standard artifacts.** A locally built compiler is used through the output of the repo's own public tasks, `./gradlew dist` (`dist/kotlinc`) or `./gradlew install` (`~/.m2`). That output is a **requirement**. klab never runs Gradle with custom scripts, never reads `build/` folders and never changes the Kotlin repo.
- **No hot reload.** The compiler changes only when you ask: <kbd>Ctrl</kbd>+<kbd>R</kbd> (`:refresh`) re-reads the distribution and restarts the worker daemon if the compiler changed. A cheap "outdated" hint tells you when that's worth doing.
- **Every feature you asked for already exists as a compiler flag**: per-module and ES2015 output, phase dumps, DCE reachability info and source maps. klab is orchestration plus visualization, not a compiler fork.
- **The REPL becomes "snippet as a document".** Kotlin/JS compiles the whole program anyway, so klab recompiles the whole snippet (with virtual `// FILE:` and `// MODULE:` sections) on save or after a debounce, and keeps revisions for diffs.
- **A built-in TUI editor** (ratatui plus a simple **nano-like, modeless** editor: you just type; Ctrl shortcuts and a command bar do the rest) is the main UI, because only klab understands the multi-file snippet format. `klab lsp` later gives external editors the same intelligence.
- **Not only local builds.** A `CompilerProvider` abstraction also loads released (`--compiler=2.2.20`), dev (`dev:<ver>`) and installed (`path:<dir>`) compilers, which enables **comparison mode**: your branch vs a release, side by side.
- **Kotlin 2.0+ only** (K2 + IR-only JS backend). One pipeline model, one flag baseline, enforced by an explicit version check.
- **Rust is a good fit** for everything except the compiler call itself. That lives in a small JVM worker (about 150–250 lines) loaded per compiler classpath.

## 2. Problem & goals

When working on the Kotlin/JS backend, the shortest path to the question "what does the compiler do with *this* code?" today is usually one of these:

- write a box test, regenerate the tests and run them through Gradle, which is slow and ceremonial for a throwaway question;
- build `dist` and call `kotlinc-js` by hand, which means remembering two long command lines (klib, then link), running Node yourself and digging through dump directories;
- use play.kotlinlang.org, which can't use your local compiler and shows no IR or DCE.

| Goal | Description |
|---|---|
| 🎯 **Instant feedback** | Type a snippet and see the JS, the output and diagnostics within about 1 second, using *your branch's* compiler. |
| 🔬 **Inspection** | Browse emitted modules, source maps, the IR before and after any lowering, and DCE reachability, including diffs between phases and between revisions. |
| 🤖 **Agent-friendly** | The same engine works headless, with stable JSON output, so coding agents can check JS backend behaviour without writing tests. |

### Primary use cases

| # | Use case | How klab answers it |
|---|---|---|
| U1 | "What does KJS emit for lambdas in per-module ES6?" | `klab js --per-module --es6`, type `fun main() { val l = {}; l() }`, open `main.mjs` in the JS tab. |
| U2 | "What did lowering X do to my code?" | `--ir-dump`, IR tab: pick a phase and view the before/after diff. |
| U3 | "Why was this declaration kept or removed by DCE?" | `--js-dce-dump`, DCE tab: reachability tree and `:dce why <decl>`. |
| U4 | "Reproduce a bug with two modules without a box test." | `// MODULE: lib` / `// MODULE: main(lib)` directives in one snippet. |
| U5 | "Did my change alter the output?" | Revisions plus `:diff`; `--compare=local,dist:../kotlin-master` for two worktrees' `dist` outputs side by side. |
| U6 | Agent verifies a fix. | `klab js snippet.kt --json --emit js,dce` |
| U7 | "Was this already like that in the release?" | `klab js --compare=local,2.2.20`: the same snippet compiled by both compilers, with JS / IR / DCE diffs (§6, §11.8). |

## 3. Constraints

| Constraint | Consequence for the design |
|---|---|
| Name: **klab** (WIP) | Binary `klab`, config `~/.config/klab`, cache `~/.cache/klab`. |
| **Don't touch the Kotlin monorepo; be portable and standalone** | No Gradle init scripts, no custom tasks, no reading of `build/` or `out/` folders. klab only reads **standard artifacts**: a kotlinc distribution directory or Maven artifacts. |
| **Local compiler = `dist` or `install` output** | To use your branch, run `./gradlew dist` (or `install`) yourself. klab treats the result exactly like a release. |
| No hot reload of the compiler | Manual refresh (<kbd>Ctrl</kbd>+<kbd>R</kbd>, `:refresh`) restarts the worker daemon only if the compiler changed. |
| Avoid box-test ceremony, but mimic test directives over time | A small directive parser inside klab, compatible with a useful subset of box-test syntax, plus an export to a real box test. |
| Rust as the implementation language (to practise it) | Rust owns the CLI, TUI, sessions, orchestration and visualization. The JVM worker is kept minimal. |
| Editing previously written code must be natural | The unit of state is a whole document, not an append-only list of cells. |
| Multi-file snippets must have correct completion | Built-in TUI editor plus a virtual-file mapping layer; later, `klab lsp`. |
| Compiler flags change between versions | `--` passthrough, flag mapping kept as data (TOML), phases discovered at runtime. |
| Released compilers must work too, not only local builds | Pluggable compiler providers (local / release / dev / path) behind one interface; the worker doesn't care where the JARs come from. |
| **Kotlin 2.0+ only** (new IR backend) | No legacy JS backend, no K1 branches; versions below 2.0 are refused unless `--force`. |

## 4. What the compiler already gives us

I checked these in `kotlin-alpha`. They're all plain CLI arguments of `K2JSCompiler`, so the tool doesn't need internal APIs to *compile* (it does for completion, see §12).

| Capability | Compiler arguments | klab feature |
|---|---|---|
| Produce a klib from sources | `-Xir-produce-klib-dir` / `-Xir-produce-klib-file` | Step 1 of every compile |
| Link a klib to JS | `-Xir-produce-js`, `-Xinclude=<klib>`, `-libraries`, `-ir-output-dir` | Step 2 of every compile |
| Output granularity | `-Xir-per-module`, `-Xir-per-file` | `--per-module`, `--per-file` |
| Target / module kind | `-target es2015`, `-module-kind`, finer `-Xes-*` switches | `--es6`, `--module-kind` |
| Source maps | `-source-map`, `-source-map-embed-sources`, `-source-map-prefix`, … | Always on; MAP tab, caret linking |
| Phase list | `-Xlist-phases` | Phase picker, completion |
| IR dumps | `-Xphases-to-dump-before/after`, `-Xphases-to-dump`, `-Xdump-directory`, `-Xverbose-phases` | `--ir-dump`, IR tab |
| IR validation | `-Xphases-to-validate-before/after` | `--ir-validate` |
| DCE | `-Xir-dce`, `-Xir-dce-print-reachability-info`, `-Xir-dce-runtime-diagnostic` | `--js-dce-dump`, DCE tab |
| Performance | `-Xdump-perf` | Timings in the status bar |

> ⚠️ **Version churn.** Exact names and availability vary by compiler version. Treat this table as a starting point; klab should discover phases and `-X` flags at runtime and fall back on the passthrough (§9). All of these exist across the supported 2.0+ range, but their exact spelling and output formats are not a stable contract.

## 5. Local builds: dist / install output as a requirement

klab is **portable and standalone**. It never builds the compiler, never injects Gradle scripts and never looks inside the Gradle build (`build/`, IntelliJ `out/`, task names, module paths). It reads only **standard, documented artifacts**, in exactly two formats:

| Format | Contents | Produced by |
|---|---|---|
| 📦 **Distribution directory** | `lib/*.jar` + `lib/kotlin-stdlib-js.klib` + `build.txt` | `./gradlew dist` in `dist/kotlinc/`. Release ZIPs and SDKMAN / Homebrew installs have the same layout. |
| 🗂 **Maven artifacts** | `kotlin-compiler-embeddable` + `kotlin-stdlib-js` at a version, resolved from POMs | `./gradlew install` into `~/.m2`. Dev builds come from the Kotlin dev repository in the same format. |

> **Requirement.** To use a locally built compiler, run `./gradlew dist` (or `./gradlew install`) in your worktree first. Both are the repo's own public tasks from its `ReadMe.md`. klab then treats your branch exactly like a release: a "local compiler" is not a special case, just another distribution or Maven version.

### How it fits together

```
You (./gradlew dist | install)
  → Resolve (DistReader / MavenReader)
  → Snapshot (~/.cache/klab/compilers/<hash>/)
  → Worker daemon (URLClassLoader over snapshot jars)
  → Refresh (Ctrl+R when you rebuild)
```

### What I checked in `kotlin-alpha`

- `dist/kotlinc/lib/` already contains `kotlin-compiler.jar` and `kotlin-stdlib-js.klib`, the same layout as the release ZIP.
- `dist/kotlinc/build.txt` holds the version, so the 2.0+ gate (§6) works the same as for releases.
- `~/.m2/repository/org/jetbrains/kotlin/kotlin-compiler-embeddable/2.5.255-SNAPSHOT` exists from an earlier `install`.

### Specifying a local compiler

| `--compiler=` | What klab reads | Typical use |
|---|---|---|
| `dist:~/Work/kotlin/kotlin-alpha` (or `local` inside a checkout) | `<repo>/dist/kotlinc/lib/*.jar`, `kotlin-stdlib-js.klib`, `build.txt` | Daily work on your branch |
| `path:<dir>/dist/kotlinc` | Any distribution directory | A copied or archived dist, SDKMAN, Homebrew |
| `m2:2.5.255-SNAPSHOT` | POMs and JARs in `~/.m2` | If you prefer `install` over `dist` |

Internally there are only **two resolvers**: a distribution-directory reader and a Maven reader. Release ZIPs are distribution directories after unzipping, and `~/.m2` is just another Maven repository.

- **Auto-detection:** if the current directory is inside a Kotlin checkout that has `dist/kotlinc`, `local` means `dist:<root>`. This only looks for an existing directory; nothing is generated.
- **No output yet:** klab doesn't build anything. It fails with a clear message instead (example below).

### Snapshot before loading

`./gradlew dist` rewrites the JARs in place. If the daemon had them open, it could crash in the middle of a compile. So klab copies (or hard-links, where possible) `lib/` into `~/.cache/klab/compilers/local-<hash>/` and loads the worker from there. The hash is computed from JAR sizes, mtimes and the `build.txt` content. Every snapshot then behaves like an immutable release, and old snapshots are removed by `klab compilers gc`.

### Manual refresh instead of hot reload

Nothing watches the compiler. It changes only when you ask, with <kbd>Ctrl</kbd>+<kbd>R</kbd> in the TUI, `:refresh` in the command bar, or `klab refresh` / `--refresh` headless:

1. **Re-resolve** the spec: read `lib/*.jar` and `build.txt` (or the POM and JAR mtimes for `m2:`) again and compute the fingerprint.
2. **Unchanged:** the status bar shows `compiler up to date (2.5.255-SNAPSHOT)` and only the current revision is recompiled. The worker stays warm.
3. **Changed:** take a new snapshot, stop the old daemon, start a new one from the snapshot and recompile the current revision: `compiler reloaded: 2.5.255-SNAPSHOT (build 14:02) · rev 8 recompiled`.
4. **Releases** never change, so refresh only recompiles.

| Detail | Behaviour |
|---|---|
| "Outdated" hint, no watcher | On each recompile klab compares the `dist` fingerprint with the running snapshot (a `stat` of about 100 files). If they differ: `● compiler outdated · ^R`. klab tells you; you decide. |
| Refresh during a compile | The job is cancelled, the daemon restarts, and the revision is marked "aborted (compiler refresh)". |
| Force restart | `:refresh!` (or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd> in terminals that can tell it apart) restarts the daemon even when nothing changed, for example after an out-of-memory error or a stuck compile. |
| Comparison mode | `:refresh` refreshes every compiler in the comparison; `:refresh local` refreshes only that one. |
| Headless | Without `klab daemon`, every `--json` run resolves the compiler from scratch, so agents always get the latest `dist`. With the daemon, use `--refresh`. |
| Optional `:build` | A convenience that runs the plain public `./gradlew dist` in a background pane and refreshes when it finishes. It's only a shortcut for the command you'd type anyway; no custom scripts. |

**No dist yet:**

```
$ cd ~/Work/kotlin/kotlin-swc-box-tests
$ klab js lambda.kt
error: no local compiler found for this checkout.
  looked for: ./dist/kotlinc/lib/kotlin-compiler.jar
  klab uses standard build outputs only. Run one of:
    ./gradlew dist      # then: klab js --compiler=local
    ./gradlew install   # then: klab js --compiler=m2:<version>
  or use a release:  klab js --compiler=2.2.20
```

**After `./gradlew dist` in another pane:**

```
✔ rev 7  410 ms  out: hi
● compiler outdated (dist/kotlinc changed 14:02) · ^R refresh
^R
snapshot  local-5c1e…  (118 jars, hard-linked)
daemon    stopped pid 41210 · started pid 41377
compiler reloaded: 2.5.255-SNAPSHOT (build 14:02)
✔ rev 8  1.9 s (cold)  out: hi
```

*Paths, PIDs, counts and timings are illustrative. Colored versions: [HTML, §5](klab-research.html#refresh).*

### The cost, honestly

- `dist` is incremental: after the first run it recompiles only the modules you changed, then **repacks `kotlin-compiler.jar`**. That repack is the price of staying standalone. It's worth timing in the spike.
- If it's too slow, `install` is the next option. It's still a standard task, and klab still only reads `~/.m2`.
- Under no circumstances does klab reach into `build/` directories or IntelliJ `out/` folders; that would bring back the repo coupling.

Released, dev and installed compilers use the same two readers. See §6.

## 6. Compiler providers & supported versions

The worker loads the compiler reflectively in its own `URLClassLoader`, so it doesn't care where the JARs come from. Every provider is just a way to obtain **(classpath, stdlib klib, version)** from a standard artifact, and all of them are built on the same two readers (distribution directory, Maven). The rest of klab (worker, two-step pipeline, Node, TUI, revisions, JSON) is the same for all of them.

| Provider | Spec | Compiler classpath | Stdlib klib | Staleness |
|---|---|---|---|---|
| **dist** (= `local` inside a checkout) | `local`, `dist:~/Work/kotlin/kotlin-swc-box-tests` | `<repo>/dist/kotlinc/lib/*.jar`, produced by `./gradlew dist` (§5) | `dist/kotlinc/lib/kotlin-stdlib-js.klib` | Fingerprint; "outdated" hint; snapshot + manual refresh |
| **m2** | `m2:2.5.255-SNAPSHOT` | `kotlin-compiler-embeddable` + transitive deps from `~/.m2`, produced by `./gradlew install` | `kotlin-stdlib-js` klib from `~/.m2` | POM / JAR mtimes; manual refresh |
| **release** | `2.2.20` or `release:2.2.20` | GitHub Releases `kotlin-compiler-<ver>.zip` → `kotlinc/lib/*.jar` (alternative: `kotlin-compiler-embeddable` + transitive deps from Maven Central) | From the same ZIP (`kotlinc/lib/kotlin-stdlib-js.klib`) or `org.jetbrains.kotlin:kotlin-stdlib-js:<ver>` | None: releases are immutable |
| **dev** | `dev:2.3.0-dev-1234` | Same Maven artifacts from the Kotlin dev / bootstrap repository (no ZIP, so POM resolution is needed) | `kotlin-stdlib-js` klib from the same repo | None |
| **path** | `path:/opt/homebrew/opt/kotlin/libexec` | Any distribution directory (`<dir>/lib/*.jar`), e.g. SDKMAN, Homebrew or a copied `dist/kotlinc` | `<dir>/lib/kotlin-stdlib-js.klib` | Fingerprint of `lib/`; manual refresh |

### The interface

```rust
// klab-core/src/compiler/provider.rs  (sketch)
pub struct ResolvedCompiler {
    pub id: CompilerId,              // "dist:kotlin-alpha@5c1e…", "release:2.2.20", …
    pub version: KotlinVersion,      // parsed from build.txt / POM version
    pub classpath: Vec<PathBuf>,
    pub stdlib_klib: PathBuf,
    pub min_java: u32,               // picks JAVA_HOME for the worker
    pub fingerprint: Option<Fingerprint>, // sizes + mtimes + build.txt; None for immutable releases
}

pub trait CompilerProvider {
    fn resolve(&self, spec: &CompilerSpec) -> Result<ResolvedCompiler>;
    fn fetch(&self, spec: &CompilerSpec, progress: &dyn Progress) -> Result<()>; // download (release/dev) or snapshot (dist/m2/path)
}

// Only two readers exist underneath:
// DistReader  — lib/*.jar + lib/kotlin-stdlib-js.klib + build.txt  (dist, path, unzipped release)
// MavenReader — POM resolution in a Maven repo                     (m2 = ~/.m2, dev = Kotlin dev repo)
```

Workers are keyed by `CompilerId`, so `local` and `release:2.2.20` can be warm at the same time, which is exactly what comparison mode needs. A refreshed local build gets a new `CompilerId` (new snapshot hash), so the restart is explicit and clean.

### Downloading without Gradle

- **Release ZIP first.** One download contains the whole classpath and the stdlib klib, with no dependency resolution. Rust: `reqwest` + `zip` + `sha2` (verify against the published checksum).
- **Dev builds** aren't published as ZIPs, so they need Maven POM resolution. Short-term shortcut: shell out to `coursier fetch`; long-term: a minimal resolver in Rust (or let the worker resolve with Maven Resolver).
- **Cache layout**, shared by all sessions:

```
~/.cache/klab/compilers/
├─ release-2.2.20/   kotlinc/lib/*.jar  kotlinc/lib/kotlin-stdlib-js.klib  klab.json  phases.txt  xflags.txt
├─ release-2.1.21/   …
├─ dev-2.3.0-dev-1234/  jars/  stdlib-js.klib  klab.json
├─ local-5c1e…/      lib/*.jar (hard-linked snapshot of dist/kotlinc)  klab.json  phases.txt
└─ m2-2.5.255-SNAPSHOT-9a0b…/  jars/  stdlib-js.klib  klab.json
```

### Supported versions: Kotlin 2.0+ only

klab targets only **2.0 and newer**: the K2 frontend plus the IR-only Kotlin/JS backend. This is a deliberate simplification, not a limitation that matters for compiler work today.

| Area | If old versions were supported | With 2.0+ only |
|---|---|---|
| Backend | Legacy JS vs IR, `-Xir-only`, `-Xuse-ir` | IR backend only; the two-step pipeline (sources → klib → JS) is the only path |
| Frontend | K1 and K2, `-language-version 1.9` quirks | K2 by default; one diagnostics and IR dump format |
| Flags | Different names per era | One base `flags.toml` plus small per-version overrides |
| Phase names | Very different lists | Smaller changes; still read from `-Xlist-phases` |
| Stdlib | `.jar` with JS inside vs `.klib` | Always a `.klib` |
| Release ZIP | Varying layouts | Stable `kotlinc/lib/*.jar` layout |
| JDK | Wide range | One modern JDK (17 or 21) covers everything |

**What still varies inside 2.0+**: the linking entry point (the Build Tools API restricts `-Xir-produce-js` / `-Xinclude` in compile operations from 2.6.0), ES target switches (`-target es2015` vs the `-Xes-*` family), the IR dump and DCE report formats, and the standalone Analysis API. All of these are handled as data or behind one interface, chosen per `ResolvedCompiler.version`.

> **The cut-off is a checked rule.** Every provider reads the version from the artifact itself (`build.txt` in a distribution or ZIP, the POM version in Maven). Below 2.0 klab refuses with `klab supports Kotlin 2.0+ (IR backend only)`; `--force` lets you try anyway, with no guarantees.

### CLI and UX

```
klab js --compiler=local                  # = dist:<checkout>, default inside a checkout with dist/kotlinc
klab js --compiler=m2:2.5.255-SNAPSHOT    # output of ./gradlew install
klab js --compiler=2.2.20                 # release, downloaded on first use
klab js --compiler=dev:2.3.0-dev-1234
klab js --compiler=path:~/kotlinc
klab js --compare=local,2.2.20            # compile with both, show diffs
klab compilers list | fetch 2.2.20 | rm 2.1.0 | gc

:compiler 2.2.20                          # TUI: switch and recompile the current revision
:diff --compiler=2.2.20 js/main.mjs       # one-off comparison against another compiler
```

- **Outside a worktree**, klab defaults to the newest cached release (or fetches the latest one). Colleagues without the monorepo can use it too.
- **Comparison mode** runs the same `VirtualProject` through two workers and reuses the existing diff views for JS, IR (phase by phase) and DCE sets. A mockup is in §11.8.
- **Completion for release compilers** stays syntactic by default: the standalone Analysis API isn't a stable published artifact per release. Use the matching dev-repo artifacts where they exist.

```
$ klab compilers list
ID                               VERSION              JAVA  SIZE    STATUS
dist:kotlin-alpha@5c1e           2.5.255-SNAPSHOT     17    310 MB  ● warm  outdated · ^R
m2:2.5.255-SNAPSHOT@9a0b         2.5.255-SNAPSHOT     17    120 MB  cached
dist:kotlin-swc-box-tests        —                    —     —       no dist/kotlinc (run ./gradlew dist)
release:2.2.20                   2.2.20               11    92 MB   ● warm
release:2.1.21                   2.1.21               11    88 MB   cached
dev:2.3.0-dev-1234               2.3.0-dev-1234       11    95 MB   cached
$ klab js --compiler=1.9.24
error: klab supports Kotlin 2.0+ (IR backend only); 1.9.24 is not supported. Use --force to try anyway.
```

*Versions, sizes and hashes are illustrative. Colored version: [HTML, §6](klab-research.html#providers-cli).*

## 7. Compile pipeline

One revision goes through these stages:

```
snippet.kt (rope buffer)                                   [Rust]
  → Directive parser → VirtualProject                      [Rust]
  → Materialize rev-N/src/<module>/<file>.kt               [Rust]
  → Step 1 per module: sources → klib (topological order)  [JVM worker]
  → Step 2: klibs → JS (+ IR dumps, DCE)                   [JVM worker]
  → Node: run box() / main()                               [Node.js]
  → Index artifacts: JS, maps, IR, DCE, stdout             [Rust]
```

### Revision layout on disk

```
~/.cache/klab/
├─ compilers/<compiler-id>/      # snapshots and downloads (§5, §6), phases.txt + xflags.txt per compiler
└─ sessions/<session-id>/
   ├─ snippet.kt                 # the document (or a symlink to the user's file)
   └─ rev-7/
      ├─ src/lib/a.kt  src/main/b.kt
      ├─ klib/lib/  klib/main/
      ├─ js/main.mjs  js/lib.mjs  js/kotlin-kotlin-stdlib.mjs  js/*.map
      ├─ ir/                     # -Xdump-directory
      ├─ dce.txt  stdout.txt  stderr.txt
      └─ result.json             # compiler id, args, diagnostics, timings, exit code
```

### Timing budget (estimates to validate in the MVP)

| Stage | Cold JVM per run | Warm worker |
|---|---|---|
| JVM start + class loading | 1–3 s | 0 |
| Step 1 (tiny snippet → klib) | 1–2 s (JIT cold) | 100–300 ms |
| Step 2 (link with stdlib, DCE) | 2–5 s | 300–1000 ms |
| Node run | 50–150 ms | 50–150 ms |

> **Conclusion:** the persistent worker isn't optional for the TUI's "live" feel. A cold JVM is acceptable only for the first MVP and for one-shot agent calls. Even there, `klab daemon` can keep the worker alive between calls.

Further speedups once it works: cache the deserialized stdlib between link calls, if the internal API allows it (a stretch goal), or try incremental cache flags (`-Xcache-directory`) for the link step.

## 8. CLI surface & flags

```
klab refresh [--force]                       # re-resolve the compiler; restart the daemon if it changed
klab js [FILE] [OPTIONS] [-- COMPILER_ARGS…] # open TUI (default when a TTY is present)
klab js FILE --compiler=SPEC                 # local | dist:REPO | m2:VER | 2.2.20 | dev:VER | path:DIR (§5, §6)
klab js FILE --compare=SPEC,SPEC             # compile with two compilers and diff
klab compilers list|fetch|rm|gc              # manage downloaded compilers
klab js FILE --json [--emit js,map,ir,dce,out] # headless, one revision, JSON on stdout
klab js -e 'fun main() { … }' --json         # inline snippet
klab phases                                  # list lowering phases of the current compiler
klab daemon start|stop|status                # keep warm workers for agents
klab lsp                                     # LSP server over snippet files (later)
klab export-box SNIPPET OUT.kt               # promote a snippet to a real box test
```

| klab flag | Maps to | Step |
|---|---|---|
| `--per-module` / `--per-file` | `-Xir-per-module` / `-Xir-per-file` | link |
| `--es6` | `-target es2015` | link |
| `--module-kind=es\|umd\|commonjs\|plain` | `-module-kind` | link |
| `--ir-dump[=P1,P2]` | `-Xphases-to-dump-after=…` `-Xdump-directory=rev/ir` | link |
| `--ir-dump-before=P` | `-Xphases-to-dump-before=P` | link |
| `--js-dce-dump` | `-Xir-dce -Xir-dce-print-reachability-info` | link |
| `--no-dce` | drop `-Xir-dce` | link |
| `--language=+Feature,-Other` | `-XXLanguage:+Feature` | both |
| `--no-run` | skip Node | n/a |

The mapping lives in `~/.config/klab/flags.toml`, so a rename is a one-line config fix:

```toml
[flags.per-module]
link = ["-Xir-per-module"]
[flags.js-dce-dump]
link = ["-Xir-dce", "-Xir-dce-print-reachability-info"]
artifacts = ["dce:stdout"]          # tells klab where the report comes from
```

## 9. Passthrough arguments

Everything after `--` is passed to the compiler unchanged. Based on `parseCommandLineArguments.kt` in `cli-base`:

| Compiler behaviour | Consequence |
|---|---|
| `--` is `FREE_ARGS_DELIMITER`: everything after it becomes a source file. | klab consumes its own `--` and never forwards it. |
| Unknown `-X…` is added to `unknownExtraFlags`, which is only a **warning**. | klab surfaces it prominently; with `--strict` it's an error. |
| A single-value argument passed twice keeps the last value and warns. | Passthrough is appended **after** klab's own arguments, so the user wins. |
| Array arguments (for example `-Xphases-to-dump-after=A,B`) are **merged**. | Passthrough *adds* to `--ir-dump`; it doesn't replace it. This is documented. |

```
klab js --per-module -- -Xfoo                    # both steps
klab js --klib-arg=-Xfoo --link-arg=-Xbar        # per step
// KLAB_ARGS: -Xfoo           (directive in the snippet)
// KLAB_LINK_ARGS: -Xbar
:args +-Xfoo  |  :args --link -Xbar  |  :args reset  |  :cmd
```

Arguments klab owns (`-ir-output-dir`, `-Xinclude`, `-libraries`, `-Xir-produce-*`, `-Xdump-directory`) can be overridden, but klab warns that "artifacts view may break". `:cmd` and `result.json` always contain the exact final argument lists, so every revision can be reproduced and pasted into a bug report.

## 10. Snippet model & directives

Instead of REPL cells, the state is **one document** that can contain several virtual files and modules. You can edit anything at any time, every compile is a whole-program compile (as Kotlin/JS needs anyway), and each successful compile is saved as a **revision** for diffs.

**Example snippet:**

```kotlin
// KLAB_ARGS: -Xir-per-module
// LANGUAGE: +ContextParameters
// MODULE: lib
// FILE: lib.kt
package lib
inline fun twice(f: () -> Unit) { f(); f() }

// MODULE: main(lib)
// FILE: main.kt
import lib.twice
fun box(): String {
    var n = 0
    twice { n++ }
    return if (n == 2) "OK" else "fail: $n"
}
```

**Resulting VirtualProject:**

```
VirtualProject {
  args.klib = []  args.link = ["-Xir-per-module"]
  language  = ["+ContextParameters"]
  modules = [
    lib  { deps: [],    files: [lib.kt  → lines 5..6]   }
    main { deps: [lib], files: [main.kt → lines 10..15] }
  ]
  entry = box()      // "OK" check
}
position map: (main.kt, 3, 5) ⇄ snippet line 12, col 5
```

### Supported directives (initial subset)

| Directive | Meaning | Origin |
|---|---|---|
| `// FILE: name.kt` | Starts a virtual file | box tests |
| `// MODULE: name(dep1, dep2)` | Starts a module; each module is a separate klib, linked in topological order | box tests |
| `// LANGUAGE: +F -G` | Language features | box tests |
| `// WITH_STDLIB`, `// ES_MODULES`, `// SPLIT_PER_MODULE`, `// TARGET_BACKEND: JS_IR` | Mapped to flags or ignored as needed | box tests |
| `// KLAB_ARGS:` / `// KLAB_KLIB_ARGS:` / `// KLAB_LINK_ARGS:` | Raw compiler args | klab |
| `// KLAB_DUMP: PhaseName` | Dump IR after this phase | klab |
| `// KLAB_RUN: none\|main\|box` | Entry point | klab |
| `// KLAB_COMPILER: 2.2.20` | Pin the snippet to a compiler (overridden by `--compiler`) | klab |

Unknown box-test directives are kept and shown in grey with a hint ("ignored by klab"), so pasting an existing test works without edits. `klab export-box` strips the `KLAB_*` directives and writes a test file in box-test format.

## 11. UI sketches

> 🖼 **The UI sketches are live HTML and can't be shown in Markdown.** Open [`klab-research.html`, §11](klab-research.html#ui) to see them. The tabs in the right panes can be clicked. Below are descriptions and direct links for each sketch; plain-text terminal outputs are reproduced as code blocks.

The visual language follows a typical ratatui app: a bordered pane per concern, a status line and a **nano-style shortcut bar** at the bottom.

### Editing model: modeless, nano-like

The editor is a plain console editor in the spirit of **nano**: there are no modes, typing inserts text, and every action is a visible Ctrl/Alt shortcut listed in the bar at the bottom. The klab commands (`:ir`, `:dce why`, `:diff`, `:args`, `:cmd`, `:compiler`, `:refresh`) are typed into a **command bar** opened with <kbd>Ctrl</kbd>+<kbd>T</kbd>. The `:` prefix is just the command syntax, shared with the plain `--watch` prompt; it's never a key you press in the editor.

| Key | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Save and compile now (otherwise a 300 ms debounce after you stop typing) |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> | Command bar with history and completion (`:ir after=…`, `:diff 6 7`, …) |
| <kbd>Ctrl</kbd>+<kbd>R</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd> | Refresh the compiler (restart the daemon if it changed) / force a restart |
| <kbd>Ctrl</kbd>+<kbd>Space</kbd> | Completion popup (it also opens automatically after `.` and in directives) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Undo / redo |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> / <kbd>F3</kbd> | Find / find next. In list panes it filters (phases, DCE tree). |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>X</kbd> / <kbd>Ctrl</kbd>+<kbd>V</kbd>, <kbd>Shift</kbd>+arrows | Usual selection and clipboard |
| <kbd>F6</kbd> / <kbd>Shift</kbd>+<kbd>F6</kbd> | Move focus to the next / previous pane (<kbd>Tab</kbd> stays indentation in the editor) |
| <kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>6</kbd> | Switch artifact tabs (JS, IR, DCE, MAP, OUT, FILES) |
| <kbd>Esc</kbd> | Close a popup or the command bar, or return focus to the editor |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Help: every shortcut on one screen |
| <kbd>Ctrl</kbd>+<kbd>Q</kbd> | Quit (asks first if there are unsaved changes) |

Inside read-only panes (IR, DCE, comparison), the arrow keys, <kbd>Enter</kbd> and the few shortcuts listed in the bottom bar are enough. There are no modal single-letter commands to remember. Key bindings are configurable in `~/.config/klab/keys.toml`. Bar notation follows nano: `^X` means <kbd>Ctrl</kbd>+<kbd>X</kbd>, `M-X` means <kbd>Alt</kbd>+<kbd>X</kbd>.

> ⚠️ **Terminal key limits.** Some combinations can't be told apart in a classic terminal: <kbd>Ctrl</kbd>+<kbd>I</kbd> is the same key as <kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>M</kbd> and <kbd>Ctrl</kbd>+<kbd>J</kbd> are the same as <kbd>Enter</kbd>, and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd> looks like <kbd>Ctrl</kbd>+<kbd>R</kbd>. klab avoids the first three, and enables the kitty keyboard protocol through `crossterm` where the terminal supports it. Force-refresh therefore always has a fallback: `:refresh!` in the command bar.

### 11.1 Main view: editor + artifacts (use case U1)

👉 **Sketch:** [klab-research.html#ui-main](klab-research.html#ui-main)

- **Left pane:** the snippet editor (`lambda.kt`, module `main`, file `main.kt`) with syntax and directive highlighting.
- **Right pane:** artifact tabs **JS · IR · DCE · MAP · OUT · FILES** for the current revision (`rev 7`).
- **Caret linking:** the caret on `l()` highlights the mapped range in the generated `main.mjs`, using the source map.
- **Bottom:** a diagnostics bar (`✔ rev 7 · klib 142 ms · link 388 ms · run 64 ms · 0 errors · 1 warning`), a status line (saved/modified, position, active flags, compiler, worker state) and the nano-style shortcut bar (`^S Save+compile`, `^T Command`, `^R Refresh compiler`, `^Space Complete`, `^F Find`, `F6 Next pane`, `M-1..6 Tabs`, `^G Help`, `^Q Quit`).

<kbd>F6</kbd> switches panes, <kbd>Alt</kbd>+<kbd>1</kbd>–<kbd>6</kbd> switch artifact tabs, <kbd>Ctrl</kbd>+<kbd>S</kbd> or a 300 ms debounce triggers a compile. As in nano, the bottom bar always shows the available shortcuts. The JS shown in the sketch is illustrative.

### 11.2 IR lowering explorer (use case U2)

👉 **Sketch:** [klab-research.html#ui-ir](klab-research.html#ui-ir)

- Three panes: a **phase list** (from `-Xlist-phases`, filterable), the IR **before** the selected phase and the IR **after** it, as a diff (`+4 −5`).
- Phases that changed the IR of *your* files are marked with `●` (stdlib filtered out).
- Shortcuts: `^N` / `^P` next / previous changed phase, `^L` only the file under the caret, `^K` Kotlin-like dump, `^F` filter, `Esc` back to the editor.

The killer feature: **"which phases touched my code, and how?"** klab dumps the IR before and after each phase, filters the dump down to the user's files, hashes each phase's output and marks the phases where it changed. Phase names in the sketch are only examples.

### 11.3 DCE explorer (use case U3)

👉 **Sketch:** [klab-research.html#ui-dce](klab-research.html#ui-dce)

- **Left:** a reachability tree with tabs `kept (214)` / `removed (3 891)` / `Δ vs rev 6`.
- **Right:** `:dce why kotlin.io.println(Any?)`, the shortest path from a root, plus what the last edit pulled in:

```
kotlin.io.println(Any?) is reachable:
  main                       entry point (exported main)
   └─ main$lambda            FUNCTION_REFERENCE in main
       └─ println(Any?)      CALL in main$lambda

Δ vs rev 6:
+ kotlin.io.println(Any?)
+ kotlin.io.BaseOutput  (+11 transitively)
size: main.mjs 1.2 KB (+0.4) · stdlib 88 KB (+6.1)
```

klab parses the reachability report (printed on stdout) into a graph. "Why" is the shortest path from a root. "Δ vs rev N" answers "what did my edit pull in?". The report format isn't a stable API, so the parser is kept separate and tolerant.

### 11.4 Completion & diagnostics in a multi-module snippet

👉 **Sketch:** [klab-research.html#ui-completion](klab-research.html#ui-completion)

- A snippet with `// MODULE: lib` and `// MODULE: main(lib)`. A completion popup after `Greeter("OK").gr` offers `greet()`, `equals`, `hashCode` and `name`, with types.
- Calling an `internal` function from `lib` in `main` gets a live error: `Cannot access 'fun secret(): Int': it is internal in module 'lib'`.

Completion and the "internal" error are correct only because klab knows that `main` and `lib` are separate modules. An external editor that sees one plain `.kt` file can't know that. That's the main argument for the built-in editor plus `klab lsp`.

### 11.5 Directive and flag completion (syntactic, available from day one)

👉 **Sketch:** [klab-research.html#ui-directives](klab-research.html#ui-directives)

Typing `// KLAB_ARGS: -Xir-per-module -Xphases-to-dump-after=Inl` opens a popup with matching phase names (from `-Xlist-phases`, cached per compiler snapshot).

The same completion engine covers directive names, `LANGUAGE:` features, `-X` flags (from the compiler's `-X` help) and phase names. No LSP will ever offer these, and they cost almost nothing to build. The phase names in the sketch are placeholders.

### 11.6 Revision diff (use case U5)

```diff
--- rev 6  js/main.mjs   (es5)
+++ rev 7  js/main.mjs   (es2015)
@@ -4,9 +4,7 @@
-function main$lambda() {
-  return function () {
-    println('hi');
-  };
-}
+function main$lambda() {
+  println('hi');
+  return Unit_instance;
+}
 function main() {
-  var l = main$lambda();
+  var l = main$lambda;
   l();
 }
```

`rev 6 → 7: flags changed (+ -target es2015) · main.mjs 1.4 KB → 1.2 KB`

Diffs work for any artifact (JS, IR dumps, DCE sets, stdout). They can compare revisions, two flag sets for the same source (`:diff --flags es5 es6`) or two compilers (`:diff --compiler=2.2.20`, see §11.8). The diff content is illustrative. Colored version: [klab-research.html#ui-diff](klab-research.html#ui-diff).

### 11.7 Headless / agent mode

```
$ klab js -e 'fun main(){ val l = {}; l() }' \
    --per-module --es6 --emit js:main,dce --json
```

```json
{
  "status": "ok",
  "compiler": { "id": "dist:kotlin-alpha@5c1e", "version": "2.5.255-SNAPSHOT",
                "source": "~/Work/kotlin/kotlin-alpha/dist/kotlinc", "outdated": false },
  "compilerArgs": { "klib": ["…"], "link": ["…"] },
  "diagnostics": [],
  "run": { "exitCode": 0, "stdout": "" },
  "artifacts": { "js:main": "…/rev-1/js/main.mjs",
                 "dce": "…/rev-1/dce.txt" },
  "inline": { "js:main": "function main$lambda() {…" },
  "timingsMs": { "klib": 142, "link": 388, "run": 61 }
}
```

Plain watch mode:

```
$ klab js lambda.kt --watch --plain
compiler: dist:kotlin-alpha 2.5.255-SNAPSHOT (warm)
✔ rev 1  530 ms  out: hi
✔ rev 2  410 ms  out: hi\n3
✖ rev 3  main.kt:5:9: error: Unresolved reference 'sun'.
✔ rev 4  402 ms  out: hi\n3
klab> :diff 2 4 js/main.mjs
(no changes)
klab>
```

Errors are printed as `file:line:col: message`, so any editor's error list or an IDE "External Tool" can parse them. The JSON schema is versioned (`"schema": 1`) so agents can rely on it. With `--compare`, the JSON has one result per compiler plus a `"diff"` object. Colored version: [klab-research.html#ui-headless](klab-research.html#ui-headless).

### 11.8 Compiler comparison: local branch vs release (use case U7)

👉 **Sketch:** [klab-research.html#ui-compare](klab-research.html#ui-compare)

`klab js --compare=local,2.2.20 --per-module --es6 lambda.kt` shows three panes:

- **Artifact tree:** which JS files differ (`main.mjs Δ 6`, `kotlin-kotlin-stdlib.mjs Δ 412`, `main.mjs.map Δ`), which IR phases differ (`●` changed / `○` same), DCE kept counts (`214` vs `229`), and whether stdout is identical.
- **`release:2.2.20 · main.mjs`** and **`dist:kotlin-alpha@5c1e · main.mjs`** side by side with removed/added lines highlighted.
- **Diagnostics bar:** both compile results with timings, plus flag differences (`-Xfoo unknown to 2.2.20 (ignored)`).
- Shortcuts: `^N` / `^P` next / previous change, `^O` swap sides, `M-I` IR phase diff, `^T` command (`:compiler …`), `Esc` back to the editor.

Both compilers get the same snippet and the same klab flags; passthrough flags unknown to one of them are reported per side. "What did my branch change compared to the release?" becomes one command instead of a box test plus a manual diff. The content is illustrative.

## 12. Language intelligence

Everything goes through one **virtual-file mapping layer** (a snippet offset ⇄ (module, file, line, col)). Directive lines are the boundaries, so the mapping is a cheap offset table that can be rebuilt on every keystroke.

| Option | Kotlin/JS accuracy | Effort | Verdict |
|---|---|---|---|
| **C. Syntactic**: tree-sitter-kotlin, identifiers in scope, directives, flags, phases | ❌ no types | Low | ✅ Day one |
| **A. Analysis API in the worker**: `analysis-api-standalone` at exactly the compiler's version, taken from `~/.m2` after `./gradlew install` (or from the dev repo), never from `build/` folders; one JS-platform source module per `// MODULE:`, depending on the stdlib-js klib | ✅ real JS platform, your build | High | 🎯 Long-term target |
| **B. JetBrains Kotlin LSP**: klab as an LSP client over the materialized files | ⚠️ JVM-centric today | Low–medium | ⚠️ Optional stopgap |

#### Why A matters for a compiler engineer

If your branch changes resolution or diagnostics, completion and red code in klab change with it, because they come from the same build you're testing. That's impossible with any IDE plugin bundled with a released compiler.

#### Worker-side sketch (A)

```kotlin
// klab-worker, loaded reflectively; names are illustrative
val session = buildStandaloneAnalysisAPISession {
    buildKtModuleProvider {
        platform = JsPlatforms.defaultJsPlatform
        val stdlib = addModule(buildKtLibraryModule { addBinaryRoot(stdlibKlib); libraryName = "stdlib-js" })
        val lib  = addModule(buildKtSourceModule { moduleName = "lib";  addSourceRoot(src("lib"));  addRegularDependency(stdlib) })
        addModule(buildKtSourceModule { moduleName = "main"; addSourceRoot(src("main")); addRegularDependency(lib); addRegularDependency(stdlib) })
    }
}
// complete(file, offset): scope symbols at caret + members of receiver type (analyze(ktFile) { … })
```

> ⚠️ The standalone Analysis API is internal and changes often. That's acceptable only because klab loads it at **exactly the same version** as the compiler (for a local build, the matching `install` publication, if the repo publishes it there; check this in the spike). Keep the protocol to Rust tiny (`complete`, `diagnostics`, `hover`) so the churn stays inside the worker. For release compilers there's no matching stable artifact, so completion falls back to syntactic (C), or to dev-repo Analysis API artifacts of exactly the same version where they exist.

#### `klab lsp`

The same mapping layer plus intelligence, exposed as an LSP server over snippet files. External editors with LSP support (VS Code, Zed, Helix, …) then get correct multi-module completion too. This is the escape hatch for anyone who prefers their own editor.

## 13. Agent / non-interactive mode

- **Same engine, no TTY:** `--json` implies no TUI and no colours, and the exit code reflects the compile and run result (`0` ok, `1` compile error, `2` runtime failure or `box() != "OK"`, `3` klab or environment error).
- **Inputs:** a file, `-e` or stdin (`klab js - --json < snippet.kt`).
- **`--emit`** selects which artifacts are inlined in the JSON (agents have limited context), for example `js:main`, `ir:after=Phase:file=main.kt`, `dce:why=foo`.
- **Daemon:** `klab daemon start` keeps the worker warm, so agent calls take about 0.5 s instead of 5 s.
- **Safety:** never builds the compiler; reports `"outdated": true` when `dist` changed after the daemon's snapshot, and `--refresh` picks it up. Runs Node with a timeout (default 10 s).
- **Pinned compilers:** `--compiler=2.2.20` makes agent runs reproducible on any machine, even without the monorepo; `--offline` forbids downloads and fails if the compiler isn't cached.
- **Docs for agents:** `klab --help-agent` prints a compact, prompt-friendly description of the commands and the JSON schema.

## 14. Architecture

| klab (Rust) | klab-worker (JVM) | Node.js |
|---|---|---|
| **providers**: `DistReader` (dist, path, release ZIP) and `MavenReader` (m2, dev); snapshots, fingerprints, manual refresh; 2.0+ version gate | Starts with only its own tiny jar (no compiler dependency) | `node --enable-source-maps` |
| **project**: directive parser, VirtualProject, position map | `URLClassLoader` over the resolved compiler classpath (a snapshot of `dist` / `~/.m2`, or a download) | Runs `main` or the harness for `box()` |
| **engine**: revisions, flag mapping, pipeline, artifact index | `K2JSCompiler().exec(collector, services, args)` via reflection | Timeout and output limits |
| **views**: JS / IR / DCE / MAP / OUT / diff models | Captures diagnostics and stdout (DCE report) | Later: d8 or browser runners |
| **tui**: ratatui app, modeless nano-like editor, shortcut bar, command bar | Optional Analysis API session | |
| **cli**: clap, `--json`, `--plain` | No hot reload: one compiler per process; refresh restarts the process | |
| **lsp** (later): `klab lsp` | | |

Process boundaries: Rust ⇄ worker over JSON-RPC on stdio (one worker per `CompilerId`, plus one per analysis session if needed); Rust ⇄ Node as a child process per run.

### Rust crate layout (cargo workspace)

```
klab/
├─ crates/
│  ├─ klab-cli/        # main binary, clap, json/plain output
│  ├─ klab-core/       # project model, directives, flags.toml, revisions, pipeline
│  ├─ klab-providers/  # DistReader, MavenReader, downloads, snapshots, version gate
│  ├─ klab-worker-client/  # spawn, JSON-RPC, restart on refresh
│  ├─ klab-views/      # DCE graph parser, IR dump splitter, source map index, diffs
│  ├─ klab-tui/        # ratatui app
│  └─ klab-lsp/        # later
└─ worker/             # Kotlin/Java, built to klab-worker.jar (embedded via include_bytes!)
```

## 15. Worker protocol

JSON-RPC 2.0 over stdio:

```
→ {"id":1,"method":"load","params":{"classpath":[…],"compilerId":"dist:kotlin-alpha@5c1e…"}}
← {"id":1,"result":{"compilerVersion":"2.4.255-SNAPSHOT","phases":[…]}}

→ {"id":2,"method":"compile","params":{"args":["-Xir-produce-klib-dir", …], "cwd":"…/rev-7"}}
← {"id":2,"result":{"exitCode":"OK","diagnostics":[{"severity":"ERROR","file":"…/main.kt","line":3,"col":13,"message":"…"}],
                     "stdout":"…","timeMs":142}}

→ {"id":3,"method":"complete","params":{"module":"main","file":"main.kt","offset":118}}
← {"id":3,"result":{"items":[{"label":"greet()","kind":"function","detail":"String"}]}}

← {"method":"log","params":{"level":"warn","message":"Flag is not supported by this version of the compiler: -Xfoo"}}
```

- The worker JAR is compiled against **nothing** from the compiler (only reflection), so one worker binary works with every `dist` or `install` output and every supported (2.0+) release. `load` is called once per process; a refresh starts a new process. It targets Java 11 bytecode, so it runs on whatever JDK the compiler needs.
- The compiler prints to `System.out` in some paths, for example the DCE reachability info. The worker redirects `System.out` per request and keeps a separate channel for the protocol (for example fd 3, or a socket), so the two never mix.
- Compiles run one at a time per worker. A newer edit cancels the pending request (by debounce in Rust; the worker can't safely interrupt the compiler mid-phase, so stale results are simply discarded).

## 16. Tech stack

| Concern | Choice | Notes |
|---|---|---|
| CLI parsing | `clap` (derive) | `#[arg(last = true)]` for `--` passthrough |
| Async runtime | `tokio` | Worker I/O, debounce, Node processes, snippet watching |
| TUI | `ratatui` + `crossterm` | Panes, tabs, popups |
| Editor widget | `tui-textarea` (default, non-modal key bindings) or a custom one on `ropey` | Modeless and nano-like. A custom one gives better Rust practice and full control over completion and highlighting. |
| Highlighting / parsing | `tree-sitter` + `tree-sitter-kotlin`, `tree-sitter-javascript` | Incremental; JS pane highlighting too |
| File watching | `notify` (+ `notify-debouncer-full`) | `--watch` on the snippet file only (the compiler is never watched) |
| Source maps | `sourcemap` | Caret linking, MAP tab |
| Diffs | `similar` | Revision, phase and flag diffs |
| Serialization | `serde`, `serde_json`, `toml` | Protocol, config, `result.json` |
| Shell-like splitting | `shell-words` | `:args`, `KLAB_ARGS` |
| Fuzzy search | `nucleo` or `fuzzy-matcher` | Phase picker, artifact picker |
| LSP | `lsp-types` + `tower-lsp` / `async-lsp` | Later |
| Paths | `directories` | XDG-style config and cache |
| Compiler downloads | `reqwest` + `zip` + `sha2` + `indicatif` | Release ZIPs, checksums, progress bar; `coursier` as a stopgap for dev builds |
| Versions | Small custom parser (handles `-dev-`, `-SNAPSHOT`, `-Beta`) | 2.0+ gate, per-version `flags.toml` overrides |
| Worker | Kotlin/JVM (or plain Java) | about 150–250 lines; built by the klab repo, not the Kotlin repo |

## 17. Alternatives considered

| Alternative | Pros | Cons | Decision |
|---|---|---|---|
| Gradle init script (`-I`) that prints the `cli-js` classpath, so klab runs from class outputs | No `dist` packaging step | Couples klab to module paths, task names and the configuration cache; klab drives Gradle; not portable | No; rejected |
| Read `build/` or IntelliJ `out/` folders directly | Fastest feedback | Undocumented layout, same coupling as above | No |
| **Require `dist` / `install` output** | Standard artifacts; same code path as releases; portable | `dist` repacks `kotlin-compiler.jar` after each change | **Yes** (§5) |
| Hot reload of the compiler (file watcher) | No manual step | Debounce on half-written JARs, classloader leaks, surprises mid-session | No; manual refresh (<kbd>Ctrl</kbd>+<kbd>R</kbd>) |
| Local builds only | Fewer moving parts | No "was it already like this in the release?"; useless without the monorepo | No; providers (§6) |
| Support pre-2.0 / the legacy JS backend | Wider history | Two backends, K1 branches, different flags and stdlib format | No; 2.0+ only, `--force` escape hatch |
| Run through box-test infrastructure | Exact test semantics | Gradle configuration on every run (tens of seconds) | No; `export-box` instead |
| Everything in Kotlin (one JVM process) | No IPC, compiler in-process | Doesn't meet the "practise Rust" goal; JVM TUIs are weaker | No (valid if speed of delivery wins) |
| GraalVM native image of the compiler | Instant start | Reflection-heavy, churns with every build | No |
| Append-only REPL cells | Familiar | Can't edit earlier code; doesn't match whole-program compilation | No; document plus revisions |
| External `$EDITOR` only | Your own editor | Doesn't understand virtual files and modules | Escape hatch (`:edit`), plus `klab lsp` |
| Modal built-in editor | Fewer keystrokes for power users | Learning curve, hidden modes, key conflicts (e.g. <kbd>Ctrl</kbd>+<kbd>R</kbd>) | No; modeless nano-like editor |
| Web UI (local server + browser) | Rich rendering (Monaco) | Leaves the terminal; another stack | Possible future frontend on the same engine |

## 18. Prior art

| Tool | Local compiler build | Released versions | Kotlin/JS output | IR / DCE | Agent-friendly |
|---|---|---|---|---|---|
| play.kotlinlang.org / kotlin-compiler-server | ✖ | ✔ (a few) | ✔ (JS) | ✖ | ~ |
| Compiler Explorer (godbolt) | ✖ (self-hosting possible) | ✔ | ~ | ✖ | ~ |
| Kotlin REPL / scripting / ki shell | ~ | ✔ | ✖ (JVM) | ✖ | ✖ |
| Box tests + IDE devkit plugin | ✔ | ✖ | ✔ | ~ (via test directives) | ~ (slow) |
| **klab** | ✔ | ✔ (2.0+, side by side) | ✔ | ✔ | ✔ |

## 19. Risks & mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| CLI flags and phase names change | Features silently stop working | `flags.toml`, runtime discovery (`-Xlist-phases`, `-X` help), passthrough, prominent unknown-flag warnings |
| Linking moves out of the "compile" operation (in the Build Tools API, `-Xir-produce-js` and `-Xinclude` are restricted for compile operations starting with 2.6.0) | Step 2 breaks on future versions | Put the link step behind one `Linker` trait in Rust and one method in the worker; switch to a dedicated entry point when it appears |
| Forgot to run `dist` after a change | Testing an old compiler | "Outdated" hint when `dist` differs from the snapshot; compiler id, version and `build.txt` shown in the status bar and the JSON. klab can't know about sources you haven't built, by design |
| `dist` is slower than compiling only `cli-js` | Longer compiler edit → try loop | Measure in the spike; use `install` if faster; the snippet loop itself stays warm |
| `dist` rewrites JARs while the daemon runs | Crashes mid-compile | Load from a hard-linked or copied snapshot, never from `dist/` directly |
| Stdlib klib out of sync with the compiler | Klib ABI errors | Always take both from the same `dist` / `install` output, in the same snapshot |
| Analysis API churn | Completion breaks | Fall back to syntactic completion automatically; keep the protocol tiny |
| IR dumps are huge | Disk and slowness | Dump only the requested phases by default; "all phases" is opt-in; garbage-collect old revisions (keep the last N) |
| Compiler writes to `System.out` | Corrupts the protocol | A separate protocol channel; per-request stdout capture |
| Memory: one warm worker per compiler, plus analysis | 2–4 GB RAM (more in comparison mode) | Shut down idle workers; `klab daemon status` |
| Flags differ between the two sides of a comparison | Misleading diffs | Resolve flags per compiler version; report flags unknown to one side next to the diff |
| Dev builds aren't available as ZIPs | Harder downloads | Start with release ZIPs; `coursier` as a stopgap; a minimal POM resolver later |
| Newer compilers require a newer JDK | Worker fails to start | `min_java` per resolved compiler; pick `JAVA_HOME` from `klab.toml` or `/usr/libexec/java_home` |
| Someone points klab at a pre-2.0 compiler | Broken pipeline | Explicit version gate with a clear error; `--force` to bypass |

## 20. Roadmap

0. **Spike (1–2 evenings).** By hand: run `K2JSCompiler` twice (klib, then link) from `dist/kotlinc/lib` with a shell script, run the result with Node, and time an incremental `./gradlew dist` vs `install`. This confirms every assumption in this report.
1. **`DistReader`.** `--compiler=local` / `dist:` / `path:`, checkout auto-detection, the "no dist" error, version from `build.txt`.
2. **`klab js FILE --json` (cold JVM).** Directive parser (FILE, MODULE, KLAB_ARGS), materialization, two-step pipeline, Node run, `result.json`, `--` passthrough. Agents can use it from this point.
3. **Release provider + version gate.** Download the GitHub release ZIP, compiler cache, `klab compilers`, 2.0+ check. An hour or two of work, and klab becomes testable without a local build.
4. **Warm worker + `--watch --plain`.** JSON-RPC worker, one per `CompilerId`; snapshot cache, manual refresh (<kbd>Ctrl</kbd>+<kbd>R</kbd>, `:refresh`) and the "outdated" hint; revisions, `:diff`, `:cmd`, `:args`. Daemon for agents.
5. **TUI v0.** Editor widget, JS / OUT / FILES tabs, diagnostics bar, debounced compile, syntactic completion for directives, flags and phases.
6. **Inspection tabs.** IR explorer (changed-phase markers, before/after diff), DCE explorer (why, Δ), source-map caret linking.
7. **Comparison mode.** `--compare` and `:diff --compiler`, reusing the revision diff views; `MavenReader` for `m2:` and `dev:`.
8. **Analysis API intelligence.** Live diagnostics and completion through the worker, multi-module aware (local compilers; syntactic fallback for releases).
9. **Ecosystem.** `klab lsp`, `export-box`, Wasm, maybe a web frontend.

## 21. Open questions

- Is there (or will there be) a stable linking entry point for Kotlin/JS that klab should target instead of `-Xir-produce-js`?
- How much of the DCE reachability output format is stable enough to parse? Possibly a small structured-output flag would be worth proposing upstream later. That would be an optional repo change, not a requirement.
- Which box-test directives matter most beyond FILE, MODULE and LANGUAGE (for example `IGNORE_BACKEND`, `JS_MODULE_KIND`, `EXPECTED_REACHABLE_NODES`)?
- Should klab also support Wasm (`K2JSCompiler` covers Wasm too)? The architecture allows it: `klab wasm` with a different runner.
- Editor widget: adopt `tui-textarea` or write a minimal modeless one on `ropey`? The second gives better Rust practice; the first is faster.
- Which release range should klab's own CI test against: every 2.x minor, or only the latest two plus the local snapshot?
- Dev builds: is `coursier` acceptable as an optional external dependency, or should klab resolve POMs itself from day one?

---

*Generated 2026-10-08, updated with compiler providers, the 2.0+ scope, the nano-like editor, the "standard artifacts only" model (`dist` / `install` required) and manual refresh. Numbers marked as estimates and code samples marked as illustrative must be validated in the spike (roadmap step 0). Markdown version of [`klab-research.html`](klab-research.html).*
