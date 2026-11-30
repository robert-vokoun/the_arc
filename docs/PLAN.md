# The Arc — Phased Implementation Roadmap (M0–M4)

**Status:** Approved Baseline (v1.0)  
**Date:** 2026-11-29  
**Architecture Reference:** [`docs/ARCHITECTURE.md`](./ARCHITECTURE.md)  
**Research Reference:** [`docs/RESEARCH.md`](./RESEARCH.md)  
**Multi-Agent Rules:** [`AGENTS.md`](../AGENTS.md)

---

## Milestone Overview

```mermaid
flowchart LR
    M0["M0: Spikes, Workspace\n& Plugin ABI"]
    M1["M1: Core Canvas, Snapping,\nFreehand, Boundaries & BYOI"]
    M2["M2: Orthogonal Routing,\nSVG/PNG/PDF & 3-Part Packaging"]
    M3["M3: WASM Add-On Host,\nCompound Auto-Layout & ARM IaC"]
    M4["M4: Terraform, Bicep,\nMermaid/Draw.io & Hardening"]

    M0 --> M1 --> M2 --> M3 --> M4
```

---

## Prerequisite Dev Environment Setup (Before M0)

Verified on local machine (`cargo 1.100.0`, `docker` installed). Run once before starting M0:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.0
# Install Binaryen (wasm-opt) via distro package manager or GitHub release
# Verify: rustc --version && trunk --version && wasm-opt --version
```

---

## M0: De-Risking Spikes, Workspace Scaffolding & Plugin ABI

**Goal:** Eliminate the top technical unknowns in 1–2 days, lock exact crate versions (`resvg 0.47` vs `0.50`, routing engine choice), initialize the Cargo workspace, and freeze `arc-plugin-abi` v1.

### Deliverables
1. **Spike 1 — `eframe 0.37` + `resvg` + `etagere` + `krilla` WASM Benchmark:**
   - Measure single-threaded WASM rasterization latency (`ms/icon` at `128px` and `256px`).
   - Compare Brotli-compressed `.wasm` size and Azure SVG fidelity for: (A) workspace-aligned `resvg 0.47` + `krilla-svg 0.8.1` vs. (B) `resvg 0.50` + `krilla-svg 0.8.1`. Lock the winner in `Cargo.toml`.
   - Verify clean WebGL2 downlevel rendering in **Linux Firefox Stable** and **Linux Chrome**.
2. **Spike 2 — Orthogonal Router Benchmark (`connector-routing 0.1.1` vs. Custom `pathfinding 4.16`):**
   - Benchmark interactive drag-time rerouting on synthetic 500-node and 2,000-node nested Azure graphs (Subscription → RG → VNet → Subnet → VM).
   - Verify ancestor-boundary obstacle exemption behavior and `16 ms` frame budget.
3. **Spike 3 — Live Microsoft Azure `.zip` Audit:**
   - Download official `Azure_Public_Service_Icons*.zip` locally (gitignored) and run a parse/render audit across every SVG to verify 100% fidelity and `<defs>` ID namespacing.
4. **Workspace & CI Foundation:**
   - Initialize `/data/code/projects/the_arc/Cargo.toml` and stub crates (`arc-core`, `arc-geom`, `arc-routing`, `arc-layout`, `arc-assets`, `arc-export`, `arc-plugin-abi`, `arc-plugin-host`, `arc-render`, `arc-ui`, `arc-app-desktop`, `arc-app-web`, `arc-cli`).
   - Implement `arc-plugin-abi` v1 request/response envelopes and guest export macros.
   - Add `.gitignore` (explicitly ignoring downloaded `.zip` / `.arcpak` vendor packs), GitHub Actions workflow template, and bundled subsetted fonts (Inter + JetBrains Mono).

### Exit Criteria
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.
- [ ] `trunk build --release` builds a working WebGL2 + WebGPU canvas with `< 3.5 MB` Brotli `.wasm`.
- [ ] Spike findings recorded in `docs/SPIKES_M0.md` locking `resvg` version and routing backend.

### Multi-Agent Assignment
- **Primary:** Claude Code (`Opus @ high`) for workspace + `arc-plugin-abi`; Codex (`high`) for Spike 1 & Spike 2 benchmarks.
- **Verification:** Antigravity (`/browser`) tests the compiled WASM spike in browser and reviews `docs/SPIKES_M0.md`.

---

## M1: Core Canvas, Snapping, Freehand, Azure Boundaries & BYOI Packs

**Goal:** Deliver a genuinely usable, smooth local-first Azure diagramming editor running on both native Linux and WebAssembly.

### Deliverables
1. **Core Scene Graph & Multi-Page Documents (`arc-core`):**
   - `slotmap` arenas for Nodes, Boundaries, Connectors, Freehand Strokes, Layers, and multi-page tabs.
   - Versioned, sorted-key `.arc.json` save/load (`BTreeMap` for clean Git diffs).
   - Deterministic reversible Patch/Transaction undo/redo stack with drag/typing coalescing.
2. **Geometry, Snapping & Freehand (`arc-geom`):**
   - `rstar` R*-tree spatial index for frustum culling, hit-testing, marquee selection, and snap lookup.
   - Configurable grid snap + smart alignment/distribution guides ON by default (`Alt` bypass) + optional print/page-boundary guides (`A4`, `Letter`, `16:9`).
   - Freehand sketch/annotation layers: Pen, Highlighter, Freehand Arrow, Eraser, Select/Move/Delete, velocity-simulated variable-width ink (`perfect_freehand`) on Linux + real `PointerEvent.pressure` on Web + RDP/Bézier compression (`simplify-polyline` + `kurbo`).
3. **Azure Hierarchical Boundaries:**
   - Parametric styled boundary boxes (`Management Group`, `Subscription`, `Resource Group`, `VNet`, `Subnet`, `Availability Zone`, `Region`, `On-Premises`).
   - Auto-parenting on drop with visual drop-target highlight, subtree drag translation, and Azure metadata inspector (Resource Type, External Key, Region, CIDR, SKU, Tags, Notes).
4. **Universal BYOI Icon Pack System (`arc-assets`):**
   - Built-in MIT/ISC starter stencils (Tabler/Lucide/Phosphor).
   - `catalog/azure-manifest.toml` taxonomy + search aliases + `nucleo-matcher` instant fuzzy palette.
   - Drag-and-drop `.zip` / `.svg` importer with deterministic `<defs>` ID namespacing: saves `.arcpak` to `~/.local/share/the_arc/packs/` on Linux and IndexedDB (`rexie`) on Web.
   - Optional Web boot fetch of `/packs/index.json` for self-hosted/containerized pre-provisioned packs.
   - Clean placeholder rendering + 1-click import banner when opening a diagram whose icon pack isn't installed yet.
5. **Canvas Renderer & Dual-Target UI (`arc-render`, `arc-ui`, `arc-app-desktop`, `arc-app-web`):**
   - Lazy `resvg` + `etagere` quantized `2048×2048` texture atlas with per-frame rasterization budget and HiDPI `pixels_per_point()` scaling.
   - `egui_tiles` dockable workspace (Stencil Palette, Canvas Tabs, Property Inspector, Layers Panel), dark + light UI themes with independent canvas background toggle, Web IndexedDB autosave, and `rfd` gesture-safe open/save.

### Exit Criteria
- [ ] `proptest` fuzz suite verifies 10,000 random undo/redo + save/load round-trip sequences with zero state divergence.
- [ ] Sustained `>= 60 FPS` pan/zoom on 500 Azure nodes + freehand sketch layers on both native Linux and WASM.
- [ ] Dragging official `Azure_Public_Service_Icons*.zip` into both Linux app and Web browser populates searchable Azure icons with crisp `10%–800%` zoom and zero gradient collisions.

### Multi-Agent Assignment
- **Primary:** Claude Code (`Opus @ high` for `arc-core` traits & `arc-render` atlas; `Sonnet @ medium` for `arc-ui` panels); Codex (`high` for `arc-geom`, snapping, freehand math, `proptest` suite, and `arc-assets` ZIP normalizer).
- **Review:** Cross-family PR review (Codex audits `arc-core`/`arc-render`; Claude Opus audits `arc-geom`); Antigravity (`/browser`) visually tests the WASM app.

---

## M2: Orthogonal Routing, SVG/PNG/PDF Export & 3-Part Packaging

**Goal:** Complete Visio/Lucidchart-grade diagramming fidelity and ship all three production release targets (Linux self-contained binary, self-hosted static web bundle, containerized web server).

### Deliverables
1. **Boundary-Aware Orthogonal Connector Routing (`arc-routing`):**
   - Magnetic 4/8-port snapping + arbitrary anchor points on nodes and boundaries.
   - Orthogonal OVG / Hanan-grid A* routing with ancestor-boundary obstacle exemption, manual waypoint/bend overrides, parallel-segment nudging, line jumps/crossings, arrowheads, and draggable edge labels.
   - Curved/straight connector modes alongside orthogonal mode.
2. **Vector & Raster Export (`arc-export`):**
   - Clean streaming SVG (`xmlwriter`) with deduplicated `<defs>` icons (namespaced IDs) and semantic `<g>` layers.
   - `1x`, `2x`, `3x`, `4x` High-DPI PNG via `resvg` + `png` of the exported SVG (100% visual parity) + Linux clipboard PNG copy (`arboard`).
   - Multi-page Vector PDF (`krilla` + `krilla-svg`) enabled by default on **both** Linux native and Web WASM.
3. **3-Part Release Packaging (`deploy/`):**
   - **Part 1:** Self-contained Linux release binary + reproducible `.AppImage` build script.
   - **Part 2:** Self-hosted `dist/` static WASM tarball + tested `deploy/nginx.conf.example` and `deploy/Caddyfile.example`.
   - **Part 3:** Multi-stage `deploy/Containerfile` (`trunk` → non-root pure-Rust `static-web-server`) with mounted `/srv/public/packs` and `/srv/public/addons` volumes.

### Exit Criteria
- [ ] Interactive drag rerouting stays under `16 ms` for 500-node nested Azure diagrams.
- [ ] Golden-image & SVG-DOM regression tests verify identical visual output across SVG, PNG (`2x`), and PDF on Linux and WASM.
- [ ] `docker build -f deploy/Containerfile` produces a `< 25 MB` non-root image that serves the WASM app cleanly with a mounted `/packs` volume.

### Multi-Agent Assignment
- **Primary:** Codex (`xhigh` for `arc-routing` OVG/nudging & export golden tests); Claude Code (`Opus @ high` / `Sonnet @ medium` for `arc-export`, connector UI handles, and `deploy/` packaging).
- **Review:** Claude Opus reviews `arc-routing`; Antigravity verifies the containerized WASM deployment live via `/browser`.

---

## M3: Sandboxed WASM Add-On Host, Compound Auto-Layout & ARM/Resource Graph IaC

**Goal:** Activate the modular Add-on architecture and deliver the first end-to-end IaC visualization workflow with smart diff/re-import.

### Deliverables
1. **Sandboxed WASM Add-On Host (`arc-plugin-host`):**
   - Linux runtime via `wasmtime 51.0.0` (fuel metering, `64 MB` memory limit, zero ambient WASI host access).
   - Web runtime via dedicated WebAssembly Worker (`WebAssembly.instantiate`, timeout watchdog, message-channel bridge).
   - Add-On Manager UI panel: list installed add-ons, inspect declared capabilities & versions, enable/disable, drag-and-drop `.wasm` add-on install, and `/addons/index.json` auto-discovery on self-hosted web.
2. **Compound Hierarchical Auto-Layout & Smart Diff/Re-Import (`arc-layout`):**
   - Recursive layered compound layout placing `Management Group → Subscription → Resource Group → VNet → Subnet → Resources` with clean padding, minimal edge crossings, and zero node overlap.
   - Deterministic `semantic.external_key` matcher for re-imports: preserves user-tweaked `(x, y)` coordinates on unchanged resources, auto-places only new resources, and surfaces removed resources in a non-destructive Diff Review drawer.
3. **First Official WASM Add-On — `addon-iac-arm`:**
   - Imports **ARM Template JSON** (`resources`, `dependsOn`, `resourceId()`, nested child resources) AND **Azure Resource Graph / `az resource list` JSON** exports into `TopologyGraph`.
   - Exports a diagram's Azure semantic graph back to a valid starter ARM Template JSON skeleton.
4. **Standalone Linux CLI Micro-App (`arc-cli`):**
   - `arc-cli import-pack`, `arc-cli render --format svg|png|pdf`, `arc-cli import-iac`, and optional `stdio` JSON-RPC bridge for desktop integration with local `az` CLI.

### Exit Criteria
- [ ] The exact same compiled `addon_iac_arm.wasm` binary runs identically on Linux (`wasmtime`) and Web (Worker).
- [ ] Intentional panic / infinite-loop test add-on traps cleanly with a user-visible error and zero host crash or document corruption.
- [ ] Importing a real multi-VNet hub-and-spoke ARM/Resource Graph fixture generates an overlap-free diagram; moving 5 nodes manually and re-importing a modified ARM file preserves all 5 manual positions while placing new resources cleanly.

### Multi-Agent Assignment
- **Primary:** Claude Code (`Opus @ high` for `arc-plugin-host` + Add-On Manager UI + `arc-cli`); Codex (`high`–`xhigh` for `arc-layout` compound layout/diff engine and `addon-iac-arm`).
- **Review:** Cross-family security & isolation audit of `arc-plugin-host` by Codex (`xhigh`).

---

## M4: Terraform, Bicep & Diagram Interop Add-Ons + Pre-Publish Hardening

**Goal:** Complete the multi-format IaC and diagram interop suite, stress-test at 2,000 nodes, and pass a full pre-GitHub-publish security and licensing audit.

### Deliverables
1. **`addon-iac-terraform` (WASM Add-On):**
   - Pure-Rust Terraform HCL (`.tf`) parser & starter skeleton exporter using `hcl-rs 0.20.0`, plus `terraform.tfstate` JSON importer mapping `azurerm_*` resources, VNet/Subnet associations, NSGs, private endpoints, and dependency edges.
2. **`addon-iac-bicep` (WASM Add-On + Optional Desktop CLI Bridge):**
   - Pure-Rust `.bicep` parser/exporter covering `resource`, `module`, `param`, `existing`, parent/child scopes, and symbolic references (runs natively in browser and Linux).
   - Optional Linux `arc-cli` bridge invoking local `bicep build --stdout` when complex Bicep expressions/loops require full ARM expansion.
3. **`addon-interop-diagrams` (WASM Add-On):**
   - Bidirectional import/export for **Mermaid** (`flowchart` / `architecture-beta`), **Draw.io (`.drawio` XML)**, and **PlantUML** export.
4. **Stress Benchmarks & Pre-Publish Hardening:**
   - 1,000–2,000 node Azure Landing Zone performance benchmark (Linux Wayland/X11 + Firefox/Chrome WASM).
   - License & repo cleanliness audit (`git ls-files` check proving zero proprietary SVGs/stencils, valid `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD-PARTY-NOTICES.md`, and complete `README.md` covering all 3 deployment modes).

### Exit Criteria
- [ ] Fixture test suites pass for real-world ARM, Resource Graph, Terraform (`.tf` + `.tfstate`), Bicep, Mermaid, and Draw.io files.
- [ ] Codex (`xhigh`) full security, WASM-size, memory-safety, and licensing audit passes with zero critical/high findings.
- [ ] Ready for initial public push to GitHub.

### Multi-Agent Assignment
- **Primary:** Codex (`high`–`xhigh` for `addon-iac-terraform`, `addon-iac-bicep`, `addon-interop-diagrams`, and final security/licensing audit); Claude Code (`Sonnet @ medium` for UI polish, docs, and CI release workflows).
- **Verification:** Antigravity (`/browser`) runs full E2E QA across self-hosted Nginx and containerized deployments.
