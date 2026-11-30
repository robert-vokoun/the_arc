# AGENTS.md — Multi-Agent Engineering Contract for *The Arc*

> **Applies to:** Antigravity, Claude Code (`CLAUDE.md` → `AGENTS.md`), OpenAI Codex CLI, and human contributors.  
> **Authoritative Docs:** [`docs/ARCHITECTURE.md`](./docs/ARCHITECTURE.md) · [`docs/PLAN.md`](./docs/PLAN.md) · [`docs/RESEARCH.md`](./docs/RESEARCH.md)

---

## 1. Project Identity & Hard Guardrails

- **Stack:** 100% pure Rust (MSRV `1.95.0+`), targeting native **Linux** (Wayland/X11) and **WebAssembly** (`wasm32-unknown-unknown`) from one shared codebase (`eframe`/`egui 0.37.0`, `wgpu 30.0.2` WebGPU + WebGL2 fallback, lazy `resvg` + `etagere` atlas, `krilla` PDF on both targets).
- **3-Part Delivery:** (1) Self-contained native Linux binary, (2) Self-hosted static `dist/` website (Nginx/Caddy/Apache), (3) Minimal non-root pure-Rust `static-web-server` container image (`deploy/Containerfile`).
- **Modular & Crash-Isolated:** Keep the core editor lean. Importers, exporters, layout engines, linters, and third-party extensions run as sandboxed Core-WASM Add-ons (`arc-plugin-abi` v1; `wasmtime 51` on Linux, Web Worker on Web) or optional standalone Linux CLI micro-apps (`arc-cli`).

### Absolute Prohibitions (NEVER Violate)
1. **NEVER commit proprietary icon assets** (Microsoft Azure, M365, Entra, Dynamics, Fabric, Cisco, AWS, GCP SVGs, or extracted draw.io stencil libraries) into Git. Only MIT/ISC/CC0 starter assets (Tabler, Lucide, Phosphor) and `catalog/azure-manifest.toml` metadata may be committed.
2. **NEVER add UI or OS-only crates to headless core crates.** `arc-core`, `arc-geom`, `arc-routing`, `arc-layout`, `arc-assets`, `arc-export`, and `arc-plugin-abi` MUST compile cleanly on `wasm32-unknown-unknown` with zero `egui`, `eframe`, `winit`, `arboard`, or `wasmtime` dependencies.
3. **NEVER put `arboard` or `wasmtime` in unconditional `[dependencies]`.** Gate Linux/native-only crates under `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` and browser-only crates (`rexie`, `wasm-bindgen-futures`, `web-sys`) under `[target.'cfg(target_arch = "wasm32")'.dependencies]`.
4. **NEVER strip `eframe`'s default features blindly** (dropping `clipboard`, `accesskit`, `wayland`, `x11`, `system_fonts`, `web_screen_reader`, or `winit/default` breaks core UX).
5. **NEVER allocate one `egui::Widget` per diagram node.** Always allocate a single canvas rect, frustum-cull via `rstar`, and draw batched primitives through `egui::Painter` / `egui_wgpu`.
6. **NEVER use `svg2pdf`** (archived upstream) or `egui_cosmic_text` (unmaintained at `egui 0.28`). Use `krilla` + `krilla-svg` for PDF and `egui 0.37`'s built-in `harfrust` + `fontique` shaping.
7. **NEVER inline raw Azure SVGs without `<defs>` ID namespacing.** Every ingested or exported icon MUST have all internal `id="..."`, `url(#...)`, and `href="#..."` references prefixed with a deterministic icon slug/hash while keeping rendered pixels identical.

---

## 2. Core Engineering Invariants

- **Coordinate Space:** World coordinates are `f64`, top-left origin, Y-down (`1.0` world unit = `1.0` logical point at `zoom = 1.0`). Always scale physical raster/atlas targets by `ctx.pixels_per_point()` to preserve crisp Wayland fractional scaling (`1.25×`, `1.5×`).
- **Deterministic Git-Diffable `.arc.json`:** Use `BTreeMap` (never `HashMap`) for serialized collections so saving an unchanged diagram produces zero diff churn.
- **Semantic Identity (`external_key`):** Never silently overwrite or discard `Node.semantic.external_key` or `Node.position_locked`; IaC diff/re-import relies on them to preserve human layout edits.
- **Undo/Redo Atomicity:** All user edits, freehand strokes, and applied Add-on `PluginResponse` patches MUST pass through `arc-core`'s reversible `PatchOp` transaction stack.
- **Boundary-Aware Routing:** Orthogonal routing MUST exempt ancestor boundaries (`Subscription`, `RG`, `VNet`, `Subnet`) containing a connector's endpoints from solid-obstacle checks.
- **WASM `rfd` Gesture Safety:** Always initiate `rfd::AsyncFileDialog::pick_file()` / `save_file()` synchronously inside the direct UI click handler turn so browsers do not block transient user activation.
- **Add-On Sandbox Safety:** Every `arc-plugin-host` invocation must enforce fuel/timeout limits and memory caps (`64 MB` default) and treat guest panics/invalid payloads as recoverable `PluginError` values.

---

## 3. Mandatory Verification Commands

Before marking any milestone task or PR complete, run all applicable checks and confirm zero errors/warnings:

```bash
# 1. Formatting & strict linting across workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# 2. Headless & unit/property tests
cargo test --workspace

# 3. WASM compile parity check (mandatory for ANY change touching shared crates or arc-app-web)
cargo check --target wasm32-unknown-unknown -p arc-core -p arc-geom -p arc-routing -p arc-layout -p arc-assets -p arc-export -p arc-plugin-abi -p arc-app-web

# 4. Full Web bundle check (when modifying UI, render, export, or deploy)
trunk build --release

# 5. Add-on WASM build check (when modifying arc-plugin-abi or addons/*)
cargo build --release --target wasm32-unknown-unknown -p addon-iac-arm

# 6. Licensing hygiene check (must output nothing)
git ls-files | grep -Ei 'Azure_Public_Service_Icons|\.arcpak$|\.vsdx$' || true
```

---

## 4. Multi-Agent Coordination Protocol (Antigravity + Claude Code + Codex)

1. **No Simultaneous Same-Tree Edits:** Never run Claude Code and Codex modifying the same working directory concurrently. Work sequentially by milestone, or isolate parallel tasks in separate `git worktree`s (e.g., `../the_arc-routing`, `../the_arc-render`) merged via small PRs.
2. **Role Split & Effort Guide:**
   - **Claude Code (`Opus @ high` for core traits/renderer/plugin host; `Sonnet @ medium` for UI panels & integration):** Primary multi-crate Rust implementation.
   - **Codex (`high`–`xhigh` for geometry, OVG routing, layout, IaC parsers, `proptest`, & security audits; `medium` for CLI/CI):** Algorithmic crates, parsers, test harnesses, and cold-eyes adversarial review.
   - **Antigravity (`High`):** Architecture orchestration, milestone planning, cross-tool synthesis, and live WASM visual/UX inspection via `/browser`.
3. **Cross-Family Review Rule:** Complex PRs implemented by one model family MUST be reviewed by a different model family (e.g., Claude Code implements `arc-render` → Codex `high` reviews edge cases; Codex implements `arc-routing` → Claude Opus `high` reviews API ergonomics and integration).
4. **Keep Docs Fresh:** If a spike or PR alters a locked crate version, ABI signature, or milestone assumption, update `docs/ARCHITECTURE.md` and `docs/PLAN.md` in the same PR.
