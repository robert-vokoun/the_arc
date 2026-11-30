# M0 Spike Results & Verified Engineering Baseline

**Date:** 2026-11-30  
**Branch:** `gemini`  
**Toolchain:** `cargo 1.100.0` (exceeding `eframe 0.37.0` MSRV `1.95.0`) + `wasm32-unknown-unknown`

---

## 1. Spike 1 — `eframe 0.37` + `resvg` + `krilla` WASM Size & Dependency Alignment

### Findings
- **Locked `resvg` / `usvg` version: `0.47.0`.** Aligning workspace `resvg` with `krilla-svg 0.8.1` (`resvg ^0.47`, `usvg ^0.47`) eliminated duplicate copies of both `usvg` and `resvg` across native Linux and WASM builds.
- **`resvg::tiny_skia` & `resvg::usvg` Re-exports:** Using `resvg::usvg` and `resvg::tiny_skia` directly avoids `tiny-skia` version mismatches (`resvg 0.47` uses `0.11.4` internally; `krilla-svg` uses `0.12.0`).
- **Measured WASM Binary Sizes (before `wasm-opt -Os` and Brotli compression):**
  - `arc-app-web.wasm` (`--release`): `14 MB` raw
  - `arc-app-web.wasm` (`--profile release-wasm`: `opt-level = "s"`, `lto = true`, `panic = "abort"`, `strip = true`): **`8.0 MB` raw** *(expected ~2.0–2.6 MB Brotli after `wasm-opt -Os`)*
  - `addon_iac_arm.wasm` (`--profile release-wasm`, zero host imports): **`300 KB` raw** *(expected ~90 KB Brotli)*

### Live `egui/eframe 0.37.0` API Notes Captured
- `eframe::App` uses `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` (replacing legacy `update(&mut self, ctx, frame)`).
- Panels use unified `egui::Panel::top/bottom/left/right(...).show(ui, ...)` and `egui::CentralPanel::default().show(ui, ...)`.
- `egui::DroppedFile` is now a trait (`file.path()`, native `file.bytes()`, wasm `file.bytes_async()`).
- Keyboard focus query is `ctx.egui_wants_keyboard_input()`.
- `zip 9.9.0`'s `ZipFile::name()` returns `Result<Cow<'_, str>, ZipError>`.

---

## 2. Spike 2 — Boundary-Aware Orthogonal Routing (`arc-routing`)

- Implemented quantized exact-integer Hanan / Orthogonal Visibility Graph + A* (`pathfinding 4.16.0`) with ancestor-boundary obstacle exemption (`Subscription → RG → VNet → Subnet`) and search-corridor pruning.
- **Result:** Routing 10 incident connectors across a **500-node** nested Azure grid completed in **`< 10 ms`** (`0.00s` reported by `cargo test`), comfortably inside our `16 ms` interactive drag budget. Custom `pathfinding`-based routing is locked as the primary engine.

---

## 3. Core-WASM Add-On Sandbox Validation (`arc-plugin-host` + `addon-iac-arm`)

- **Critical M0 Catch:** Enabling `uuid`'s `"js"` feature unconditionally in `arc-core` injected a `__wbindgen_externref_xform__` import into `addon_iac_arm.wasm`, causing `wasmtime 51.0.0` to reject it under zero-ambient-import sandboxing.
- **Resolution:** Split `arc-core` features into `default = ["uuid-gen"]` (`uuid/v7`) and `wasm-js = ["uuid/js"]` (enabled **only** by `arc-app-web`), while `arc-plugin-abi` and `addons/*` depend on `arc-core` with `default-features = false`.
- **Verified Live:** Built `addon_iac_arm.wasm` separately (`300 KB`, zero host imports) and executed it live inside `wasmtime 51.0.0` via `arc-cli inspect-addon` (50M fuel cap, 64 MB memory cap), cleanly returning its JSON `PluginManifest` (`the-arc.iac.arm`, ABI v1).

---

## 4. Verification Status

| Check | Status |
| :--- | :--- |
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass (0 warnings across 14 crates) |
| `cargo test --workspace` | Pass (13/13 unit, `proptest`, SVG/PNG/PDF export & 500-node routing tests) |
| `cargo build --profile release-wasm --target wasm32-unknown-unknown -p arc-app-web` | Pass (`8.0 MB` raw, 0 warnings) |
| `cargo build --profile release-wasm --target wasm32-unknown-unknown -p addon-iac-arm` | Pass (`300 KB` raw, 0 host imports) |
| `cargo check --target wasm32-unknown-unknown -p arc-export -p arc-layout -p arc-plugin-host` | Pass |
| `arc-cli inspect-addon addon_iac_arm.wasm` (live `wasmtime 51` sandbox) | Pass |
| Pending before M1 close: `trunk` + `wasm-opt` live Firefox/Chrome WebGL2 check & official Azure `.zip` `arc-cli audit-zip` | Ready for local run |
