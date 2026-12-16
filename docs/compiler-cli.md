# Kotlin compiler CLI: JVM and Wasm

How to compile and run Kotlin/JVM and Kotlin/Wasm with the standalone compiler jar
(`kotlinc/lib/kotlin-compiler.jar` from the GitHub dist). The jar is self-contained:
plain `java -cp` works. All commands verified against Kotlin 2.5.0-RC2.

## Entrypoint classes

| Target | Class |
|---|---|
| JVM | `org.jetbrains.kotlin.cli.jvm.K2JVMCompiler` |
| Wasm | `org.jetbrains.kotlin.cli.js.KotlinWasmCompiler` |
| JS (reference) | `org.jetbrains.kotlin.cli.js.K2JSCompiler` |

`JAR=kotlinc/lib/kotlin-compiler.jar` below.

## Kotlin/JVM

One phase. Minimal args: sources + `-d`.

```bash
# Compile to classes
java -cp "$JAR" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler hello.kt -d out

# Run: stdlib must be on the runtime classpath
# (inline-only programs like a bare println work without it, real ones don't)
java -cp "out:kotlinc/lib/kotlin-stdlib.jar" HelloKt
```

Self-contained jar — stdlib bundled, runs with `java -jar`:

```bash
java -cp "$JAR" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler hello.kt -include-runtime -d hello.jar
java -jar hello.jar
```

## Kotlin/Wasm

K2 cannot compile source to an executable `.wasm` in one step
("it is not possible to produce a KLIB and compile the resulting JavaScript artifact
at the same time"), so it needs the same two-phase shape as the JS pipeline:
compile to klib, then link.

```bash
# 1) klib. Default target is wasm-js; the dist's wasm stdlib is required via -libraries
java -cp "$JAR" org.jetbrains.kotlin.cli.js.KotlinWasmCompiler hello.kt \
  -libraries kotlinc/lib/kotlin-stdlib-wasm-js.klib \
  -ir-output-dir build/klib -ir-output-name main
# → build/klib/main.klib

# 2) Link to an executable
java -cp "$JAR" org.jetbrains.kotlin.cli.js.KotlinWasmCompiler \
  -Xir-produce-js -Xinclude=build/klib/main.klib -Xwasm-target=wasm-js \
  -libraries kotlinc/lib/kotlin-stdlib-wasm-js.klib \
  -ir-output-dir build/web -ir-output-name main
# → main.wasm, main.mjs, main.js-builtins.mjs, main.import-object.mjs

# Run with Node
node build/web/main.mjs
```

WASI target: pass `-Xwasm-target=wasm-wasi` in **both** phases — phase 1 resolves against
the default (wasm-js) stdlib without it and fails. Use `kotlin-stdlib-wasm-wasi.klib` in
`-libraries` in both phases. Link output is just `main.wasm` + `main.mjs` (no js-builtins or
import-object glue). Run the same way — the `.mjs` initializes Node's built-in WASI:

```bash
node build/web/main.mjs
# (node) ExperimentalWarning: WASI is an experimental feature …  — harmless, on Node ≥ 20

## Useful args

| Flag | Target | Meaning |
|---|---|---|
| `-classpath` / `-cp` | JVM | User classpath for resolution |
| `-jvm-target <v>` | JVM | Bytecode target, 1.8–28, default 1.8 |
| `-include-runtime` | JVM | Bundle stdlib into the `-d app.jar` |
| `-no-stdlib` / `-no-jdk` / `-no-reflect` | JVM | Don't auto-add stdlib/JDK/reflect to compile classpath |
| `-jdk-home`, `-module-name` | JVM | Custom JDK; `.kotlin_module` name |
| `-Xir-produce-js` / `-Xinclude` / `-nopack` | Wasm/JS | Executable vs klib; klibs to link; unpacked klib dir |
| `-Xwasm-target={wasm-js\|wasm-wasi}` | Wasm | Pick wasm target |
| `-Xwasm-debug-info`, `-Xwasm-generate-wat`, `-Xwasm-enable-asserts` | Wasm | Debug info/DWARF, `.wat` dump, asserts |
| `-language-version` / `-api-version` / `-opt-in` | both | Language mode, API mode, opt-ins |
| `-nowarn` / `-Werror` / `-Wextra` / `-verbose` | both | Diagnostics control |
| `@argfile`, `-J<option>` | both | Args from file; pass-through to JVM |

## Version note

`KotlinWasmCompiler` and the `kotlinc-wasm` script don't exist in 2.2.21 (only
`K2WasmCompilerImpl`, no `main`). There, wasm via CLI was `K2JSCompiler -Xwasm`
(deprecated since 2.4.0). kbox installs GitHub dists, so a Wasm target should
require a dist that ships `kotlinc-wasm` (≈2.3+).
