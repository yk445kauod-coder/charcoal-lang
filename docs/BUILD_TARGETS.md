# Build targets

The IDE builds applications, not just scripts. Native and web outputs embed the
Cortex VM, GC and standard library, so a finished app does not need Cortex,
Rust, Python, Node or any other language runtime installed. The Android target
writes a ready-to-build project and builds the APK when the SDK is present.

Open the hammer icon in the IDE activity bar, choose a target, and press
**ابنِ**.

## Targets

| Target | Output | Runs on | Notes |
| --- | --- | --- | --- |
| `web` | `dist/web/index.html`, `cortex.wasm`, `app.cortexc` | Any static host | No server, no Node, no build step at runtime. |
| `wasm` | `dist/wasm/cortex.wasm`, `<name>.cortexc`, `README.txt` | Browsers and WASI-style embedders | Embed the runtime in your own page or app. |
| `exe` | `dist/exe/<name>.exe` | Windows | Built when the IDE runs on Windows. |
| `linux` | `dist/linux/<name>` | Linux | Built when the IDE runs on Linux. |
| `macapp` | `dist/macapp/<name>.app` | macOS | Bundle with `Info.plist`; built on macOS. |
| `apk` | `dist/android/` Gradle project | Android | Uses a WebView around the web build. Produces an APK automatically when Android SDK and Gradle are installed; otherwise it writes a ready-to-build project. |

The IDE marks targets that cannot be produced on the current operating system
as unavailable instead of creating a mislabelled binary. Build native targets on
the operating system they target.

## Web output

`web/index.html` is self-contained apart from its two sibling files. Serve the
folder with any static file server, or open it through a local server if the
browser blocks `file://` WebAssembly fetches. It uses:

- `cortex.wasm` — the Cortex runtime.
- `app.cortexc` — the compiled program bytecode.

## Android output

`dist/android/` contains `settings.gradle`, `build.gradle`, the app module,
`MainActivity.java`, a WebView layout, and the web assets under
`app/src/main/assets/web/`. Run:

```bash
cd dist/android
gradle assembleDebug
```

The APK is written to `app/build/outputs/apk/debug/`.

## Rebuilding the WASM runtime

The IDE embeds a prebuilt runtime at
`crates/cortex-ide/assets/cortex_wasm.wasm`. Refresh it after VM or standard
library changes:

```bash
bash scripts/build-wasm-runtime.sh
cargo build -p cortex-ide
```

## IDE API

The panel uses two local endpoints:

```text
GET  /api/build/targets
POST /api/build   {"target":"web","source":"optional source","name":"optional.cortex"}
```

`source` and `name` are optional; without them the project entry file is used.
The response lists the output directory and generated files.

## CLI builds

The CLI builds standalone native executables and `.cortexc` bytecode:

```bash
cortex build app.cortex
cortex build app.cortex --emit bytecode --output app.cortexc
```

The IDE build targets use the same bytecode and native artifact pipeline, then
package the result for the selected platform.
