# The Arc — Project Notes, Research & Planning Guide

**Project Path:** `/data/code/projects/the_arc`  
**Created:** 2026-11-29  
**Goal:** Build a fast, modern technical diagramming tool in Rust (similar in function to Visio and Lucidchart, not a copy) targeting both **native Linux** and **Web (WebAssembly)**. Initial domain focus is **Microsoft Azure, cloud, and networking architecture**, with up-to-date symbols/icons, **grid snapping + smart guides**, and **freehand drawing**. Will be published to GitHub after the initial build.

### Project Documentation Index
- **Deep Research Report:** [`docs/RESEARCH.md`](./docs/RESEARCH.md)
- **Technical Architecture Specification:** [`docs/ARCHITECTURE.md`](./docs/ARCHITECTURE.md)
- **Phased Implementation Roadmap (M0–M4):** [`docs/PLAN.md`](./docs/PLAN.md)
- **Multi-Agent Engineering Contract:** [`AGENTS.md`](./AGENTS.md) *(symlinked as `CLAUDE.md`)*

---

## 1. Locked-In Architectural & Product Decisions (Completed via `/grill-me`)

- [x] **GitHub Visibility & Bring-Your-Own-Icons (BYOI) Licensing:** **Public MIT/Apache GitHub repo.**
  - Bundle open-licensed starter icons (Tabler MIT / Lucide ISC / Phosphor MIT) + parametric Azure boundary shapes out of the box.
  - Commit metadata/taxonomy/aliases only (`catalog/azure-manifest.toml`); never commit proprietary Microsoft/Cisco/AWS/GCP SVGs.
  - Users can import **any** icons/symbols/resources they have rights to (Azure `.zip`, M365, Cisco, custom SVGs) via drag-and-drop on Desktop (`~/.local/share/the_arc/packs/`) and Web (IndexedDB), **PLUS** optional server-side `/packs/index.json` volume auto-discovery for self-hosted/containerized deployments.
- [x] **100% Pure-Rust Tech Stack:** **`eframe` / `egui` `0.37.0`** (`wgpu 30.0.2` WebGPU + WebGL2 fallback, Rust MSRV 1.95+) + lazy **`resvg 0.50.0` / `tiny-skia 0.12.0` + `etagere 0.3.0`** quantized GPU texture atlas + pure-Rust headless core crates (`slotmap`, `rstar`, `kurbo`, `pathfinding`, `nucleo-matcher`). Maximize pure Rust across every component.
- [x] **3-Part Delivery Architecture:**
  1. **Self-contained native Linux desktop app** (no Docker/container runtime needed to run).
  2. **Containerized website** (minimal pure-Rust static web server container with Brotli/WASM MIME & optional mounted `/packs` volume).
  3. **Self-hosted static website** (`dist/` WASM bundle runnable directly on Nginx, Caddy, Apache, or any static web server).
- [x] **Hybrid Modularity & Sandboxed Add-On System:**
  - Lean, crash-isolated core host app + versioned Rust crate boundaries so individual capabilities upgrade without corrupting the whole.
  - Upgradable capabilities (IaC importers/exporters, auto-layout, linters, custom exporters) AND third-party **Add-ons** run as **sandboxed WASM plugins** (executing identically on Linux via `wasmtime` AND in Web browsers), complemented by optional standalone Linux CLI micro-apps (`stdio`/JSON-RPC) for OS/CLI tooling integration.
- [x] **Freehand Drawing (v1):** Smooth pen, highlighter, and freehand arrows on toggleable sketch/annotation layers using velocity-simulated variable-width ink on Linux (`winit 0.30.13` limitation) and real `PointerEvent` pressure on Web; strokes are selectable, movable, and erasable as objects.
- [x] **Azure Semantics + IaC Import/Export & Smart Re-Import:**
  - Smart hierarchical boundary boxes (`Subscription → Resource Group → VNet → Subnet → Availability Zone / On-Premises`) with auto-parenting on drop, boundary-aware orthogonal routing, and structured Azure metadata (Resource Type, Resource ID, Region, CIDR, SKU, Tags, Notes).
  - **First-class Import & Export** across: **ARM Template JSON & Azure Resource Graph / CLI JSON**, **Terraform (`.tf` HCL + `.tfstate`)**, **Azure Bicep (`.bicep`)**, and **Mermaid / Draw.io XML / PlantUML**.
  - **Built-in hierarchical compound auto-layout + smart diff/re-import:** deterministic resource identity keys preserve manual `(x, y)` coordinates on unchanged resources while auto-placing only newly added ones.
- [x] **Visual Exports (v1):** Clean vector **SVG** (namespaced `<defs>`), high-DPI **PNG** (`1x–4x`), and vector **PDF (`krilla`)** enabled by default on **BOTH** Linux native and Web WASM (evaluate aligning `resvg` version vs. WASM size during M0 Spike 1).
- [x] **Document Model & Collaboration:** Local-first single-user in v1 with **multi-page/tab** documents, Git-diffable versioned `.arc.json`, IndexedDB autosave on Web, and deterministic reversible undo/redo patch ops kept CRDT-ready for future collaboration.
- [x] **Canvas UX & Theming:** Infinite pan/zoom canvas with toggleable print/page-boundary guides (A4/Letter/16:9), grid snap + smart alignment guides ON by default (`Alt` bypass), and dark + light themes with independent canvas background toggle for clean export previewing.
- [x] **Milestone Roadmap Sequence:**
  - **M0:** Tech spikes (`eframe 0.37` + `resvg` + `krilla` WASM size/WebGL2 benchmark, `connector-routing` vs `pathfinding`, live Azure `.zip` audit) + Cargo workspace + Plugin ABI contract.
  - **M1:** Core canvas, snapping, freehand sketch layers, Azure boundary nesting, BYOI icon packs (Desktop + Web IndexedDB + `/packs/index.json`).
  - **M2:** Orthogonal routing + SVG/PNG/PDF export + 3-part Linux/Container/Self-Hosted Web packaging.
  - **M3:** Sandboxed WASM Add-on Host (`wasmtime` + Web) + ARM/Resource Graph JSON import/export + hierarchical compound auto-layout & diff re-import.
  - **M4:** Terraform (`.tf`/`.tfstate`), Bicep (`.bicep`), and Mermaid/Draw.io/PlantUML Add-ons.

---

## 2. Deep Research Prompt (Run First)

**Why run this first:** Picking the wrong Rust GUI/canvas stack or SVG rendering path (e.g., `egui` vs. `vello` + `wgpu` vs. `iced` vs. `bevy` + `egui`, or rasterized vs. GPU-tessellated SVGs in WASM) is expensive to unwind later. You also want up-to-date clarity on Microsoft Azure Architecture Icons licensing/redistribution before pushing to GitHub.

Save the output of this session to `/data/code/projects/the_arc/docs/RESEARCH.md`.

```markdown
I am designing an open/personal diagramming tool in Rust ("The Arc") similar in function to Visio and Lucidchart (not a clone), initially specialized for Microsoft Azure, cloud, and networking architecture diagrams. It must target BOTH native Linux desktop (Wayland/X11) and Web (WebAssembly) from a shared Rust codebase, support infinite-canvas pan/zoom, grid snapping + smart alignment guides, orthogonal/routed connectors, container/group nodes (e.g., VNet, Subnet, Resource Group, Subscription), and smooth freehand drawing/annotations.

Please conduct an in-depth technical comparison and produce an actionable report covering:

1. **Rust Cross-Platform (Linux + WASM) 2D Canvas & UI Stack Comparison**:
   - Compare: (a) `egui`/`eframe` + custom canvas/SVG pipeline, (b) `vello` / Linebender ecosystem (`wgpu` + `winit` + `egui` or `xilem`), (c) `iced` (wgpu/tiny-skia), (d) `bevy` + `bevy_egui`, and (e) Rust core engine (WASM + native) with a thin UI shell (e.g., `tauri` / `dioxus` / custom HTML5 Canvas/WebGL).
   - Evaluate specifically for: crisp high-DPI SVG rendering at arbitrary zoom (10%–800%), 60–120 FPS with 500–2,000 Azure icons + connectors, WASM bundle size & WebGPU/WebGL2 browser compatibility, Linux Wayland/X11 clipboard/file-dialog/HiDPI stability, and text rendering quality (labels inside/around icons and containers).

2. **SVG Ingestion & Rendering in Rust (Native + WASM)**:
   - Compare `resvg`/`usvg`, `vello_svg`, `lyon` tessellation, and dynamic mipmap/atlas caching for rendering 800+ official Microsoft Azure SVGs (which contain gradients, `<defs>`, clip paths, and nested transforms).
   - Recommend the best strategy for fast startup, low memory, and crisp zoom on both Linux and WASM.

3. **Microsoft Azure, Cloud, & Networking Icon Sources + Licensing for GitHub**:
   - Identify the latest official Microsoft Azure Architecture Icons package, Microsoft 365 / Entra / Dynamics / general cloud & networking icon sets (including CNCF / Kubernetes / Cisco-style generic networking alternatives that are cleanly licensed).
   - Detail Microsoft's exact Terms of Use regarding bundling/redistributing Azure SVGs in a GitHub repository vs. downloading/compiling an icon pack at build time or runtime via a manifest/fetcher script.

4. **Core Diagramming Algorithms & Rust Crates**:
   - Recommend proven crates and algorithms for: spatial indexing (`rstar` R-tree), orthogonal connector routing with obstacle avoidance (visibility graphs / A* / libavoid-style routing), freehand stroke smoothing & simplification (Catmull-Rom / Douglas-Peucker / `kurbo` / `perfect-freehand` ports), command-pattern undo/redo, and vector export (clean SVG, high-DPI PNG, PDF).

5. **Final Recommendation**:
   - Give a single decisive primary stack recommendation and a runner-up, with exact crate versions and known pitfalls on Linux + WASM.
```

---

## 3. Multi-Agent Approach: Antigravity + Claude Code + Codex

### Tool Roles, Model Tiers & Effort Levels

| Tool | Best Role in *The Arc* | Recommended Model Tier | Typical Effort Level |
| :--- | :--- | :--- | :--- |
| **Antigravity** | Orchestration, interactive planning (`/plan`, `/grill-me`), parallel workstreams, live browser visual inspection of the WASM build (`/browser`). | **Gemini Pro / Flagship** (planning, architecture, visual/UX review); **Gemini Flash** (docs, taxonomy, scaffolding). | **High** for architecture, canvas UX, and cross-target debugging; **Medium** for routine UI wiring. |
| **Claude Code** | Primary Rust systems & UI implementation engine: multi-crate architecture, traits, borrow-checker-clean refactors, undo/redo, selection, rendering, UI panels. | **Claude Opus** (core engine, lifetimes, renderer, tough bugs); **Claude Sonnet** (daily feature implementation, UI panels, unit tests). | **Opus @ `high`–`xhigh`** for core architecture & hard bugs; **Sonnet @ `medium`–`high`** for standard features; **`low`** for boilerplate/lint fixes. |
| **Codex (OpenAI CLI)** | Pure-algorithm Rust crates (R-tree hit-testing, A* orthogonal routing, freehand stroke math), property tests (`proptest`), asset/CLI pipelines, and independent adversarial code review. | **Top Codex / GPT Reasoning Model** (highest coding-reasoning tier). | **`high`–`xhigh`** for routing/geometry math, perf bottlenecks, and adversarial PR reviews; **`medium`** for test suites, icon CLI, CI; **`low`** for quick patches. |

### Phase-by-Phase Execution Matrix

| Phase | Goal | Primary Tool & Model | Effort | Cross-Check / Reviewer |
| :--- | :--- | :--- | :--- | :--- |
| **0. Deep Research** | Validate Rust stack (Linux + WASM), SVG rendering, Azure icon licensing. | Deep Research | Max | Synthesize into `docs/RESEARCH.md` |
| **1. Spec & Architecture** | Cargo workspace layout, scene graph, coordinates, snapping/freehand state machines, `.arc.json` schema, milestones. | **Antigravity** (Flagship, `/plan` + `/grill-me`) | **High** | **Claude Code (Opus, `high`)** + **Codex (`high`)** critique RFC before coding |
| **2. Core Engine (`arc-core`)** | Zero-UI pure Rust crate: scene graph, containers (VNet/Subnet), layers, undo/redo commands, serialization. | **Claude Code (Opus → Sonnet)** | **Opus: `high`** / **Sonnet: `medium`** | **Codex (`high`)** writes `proptest` invariants & fuzzes undo/redo |
| **3. Geometry, Snapping & Freehand (`arc-geom`)** | Grid snap, smart guides, port snap, R-tree spatial index, freehand smoothing/Bezier fitting, orthogonal routing. | **Codex (Top Coding Model)** | **`high`–`xhigh`** | **Claude Code (Opus, `high`)** reviews API & integrates into `arc-core` |
| **4. Icon Catalog & Pipeline (`arc-assets` + CLI)** | Fetch/normalize official Azure + cloud/networking SVGs, generate manifest/tags/aliases/search index, license-safe packaging. | **Codex** (fetcher/normalizer CLI) + **Antigravity** (Azure taxonomy/aliases) | **`medium`** | **Claude Code (Sonnet, `medium`)** integrates native + WASM lazy loading |
| **5. Renderer & Dual-Target Shell (`arc-render`, `arc-app`)** | 2D/GPU canvas renderer, crisp SVG zoom caching, camera pan/zoom, handles, sidebar/inspector, Linux + WASM (`trunk`). | **Claude Code (Opus/Sonnet)** | **Opus: `high`** (renderer) / **Sonnet: `medium`** (UI) | **Antigravity (`/browser`)** inspects live WASM UI & files interaction/visual bug reports |
| **6. Export, Polish & Hardening** | Vector SVG/PNG/PDF export, shortcuts, clipboard, 1,000-node benchmarks, Wayland/X11 + browser matrix. | **Claude Code (Sonnet)** + **Codex** (benchmarks & SVG accuracy) | **`high`** | **Codex (`xhigh`)** full security, memory & WASM-size audit before GitHub push |

### Multi-Agent Coordination Rules
1. **Strict Headless Core:** Keep ~70% of logic in pure Rust crates (`arc-core`, `arc-geom`, `arc-routing`, `arc-export`) with zero UI/WASM dependencies so `cargo test` is instant for every agent.
2. **Single Contract File:** Maintain `AGENTS.md` with crate boundaries, coordinate conventions (world vs. screen space), and required verification commands (`cargo test`, `cargo clippy --workspace --all-targets`, `trunk build`). Symlink `CLAUDE.md -> AGENTS.md`.
3. **Git Worktree Isolation:** Never let two tools edit the same working tree simultaneously. Run sequentially by milestone or isolate parallel tasks in separate `git worktree`s (e.g., Claude on `feat/canvas-renderer`, Codex on `feat/orthogonal-router`), merging via small PRs.
4. **Cross-Family Review:** Code written by Claude Code gets reviewed by Codex (or Antigravity), and vice versa.
5. **Antigravity Slash Commands to Leverage:**
   - `/grill-me` — interactively surface edge cases before locking the architecture.
   - `/plan` — build the milestone plan in Antigravity before code generation.
   - `/boost` — deep multi-perspective design when hitting gnarly rendering, WASM, or routing problems.
   - `/browser` — visually inspect and interact with the live WASM build once it compiles.

---

## 4. Master Planning Prompt (Run After Deep Research)

Feed this prompt (along with `docs/RESEARCH.md` and answers from Section 1) into **Antigravity** or **Claude Code (Opus @ `high`)**:

```markdown
We are planning a new greenfield Rust application called **The Arc** located at `/data/code/projects/the_arc`. Do NOT write implementation code yet — produce a comprehensive architectural specification and phased implementation plan.

### Product Vision
- A fast, keyboard-friendly, 100% pure-Rust technical diagramming tool similar in capability to Visio and Lucidchart, with its own clean, modern UX (not a visual clone).
- **Phase 1 Domain Focus:** Microsoft Azure architecture, general cloud patterns, and networking diagrams, with a universal **Bring-Your-Own-Icons (BYOI)** pack system so users can import any icons/symbols they have rights to (Microsoft Azure `.zip`, M365, Cisco, custom SVGs) alongside built-in MIT/ISC starter icons (Tabler/Lucide/Phosphor) and parametric semantic boundaries (`Subscription → Resource Group → VNet → Subnet → Availability Zone / On-Premises`).
- **Accurate IaC Visualization (Top Priority):** First-class import/export across **ARM JSON + Azure Resource Graph JSON**, **Terraform (`.tf` + `.tfstate`)**, **Bicep (`.bicep`)**, and **Mermaid / Draw.io XML / PlantUML**, powered by hierarchical compound auto-layout and deterministic resource-ID diff/re-import that preserves manually positioned `(x, y)` coordinates.
- **Modular Micro-App & Sandboxed Add-On Architecture:** Lean crash-isolated core host app + sandboxed **WASM Add-ons** (running identically on Linux via `wasmtime` and in browsers) + optional standalone Linux CLI micro-apps (`stdio`/JSON-RPC) so importers, exporters, layout engines, and third-party add-ons upgrade independently without corrupting the core editor.
- **Dual Drawing Paradigms:**
  1. **Precision / Structured Mode:** Infinite pan/zoom canvas with optional print/page-boundary guides (A4/Letter/16:9), grid snapping + smart alignment guides ON by default (`Alt` bypass), magnetic ports, boundary auto-parenting/nesting, and boundary-aware orthogonal/curved routed connectors with labels.
  2. **Freehand Drawing Mode:** Smooth pen, highlighter, and freehand arrows on toggleable sketch/annotation layers using velocity-simulated variable-width ink on Linux and real `PointerEvent` pressure on Web; selectable, movable, and erasable as objects.
- **3-Part Delivery Targets (Public MIT/Apache GitHub Repo):**
  1. **Self-contained native Linux desktop executable** (Wayland + X11, no container runtime needed, local `.arcpak` packs, native file dialogs & clipboard).
  2. **Containerized website** (minimal pure-Rust static file server container serving WASM with Brotli/WASM MIME + optional mounted `/packs/index.json` volume).
  3. **Self-hosted static website** (`dist/` WASM bundle runnable directly on Nginx, Caddy, or Apache, with IndexedDB autosave + drag-and-drop `.zip` import + optional `/packs/index.json` auto-discovery).

### Inputs
- Reference `/data/code/projects/the_arc/docs/RESEARCH.md` (verified crate versions & constraints) and all locked-in decisions in `/data/code/projects/the_arc/NOTES.md`.

### Deliverables Required
Create a detailed architectural specification (`docs/ARCHITECTURE.md`), milestone plan (`docs/PLAN.md`), and multi-agent contract (`AGENTS.md` + symlink `CLAUDE.md`) covering:
1. **Tech Stack Lock-In:** `eframe`/`egui 0.37.0` (`wgpu 30.0.2`, WebGPU + WebGL2 fallback, Rust MSRV 1.95+), lazy `resvg` + `etagere` quantized texture atlas, `krilla` PDF enabled on both Linux & WASM, and `wasmtime` / browser WASM plugin host.
2. **Cargo Workspace & Modularity Architecture:** Clean crate separation (`arc-core`, `arc-geom`, `arc-routing`, `arc-layout`, `arc-assets`, `arc-render`, `arc-export`, `arc-plugin-abi`, `arc-plugin-host`, `arc-app-desktop`, `arc-app-web`, `arc-cli`, plus modular `addons/*` crates) with strict dependency rules and crash-isolation boundaries.
3. **Data Model, Semantic IR & File Format:**
   - Multi-page/tab scene graph schema (`slotmap` arenas: Nodes, Hierarchical Boundaries, Connectors/Anchors, Freehand Strokes, Labels, Layers, plus deterministic `external_ref` resource IDs & structured Azure metadata for IaC diff/re-import).
   - Versioned, Git-diffable `.arc.json` format + deterministic reversible undo/redo patch ops (CRDT-ready for future collaboration).
4. **Canvas, Snapping & Freehand Design:**
   - World/screen transforms, infinite pan/zoom + toggleable page guides, `rstar` R*-tree culling/hit-testing, grid + smart-guide snapping (`Alt` bypass), dark/light UI with independent canvas background toggle, and freehand stroke pipeline (`perfect_freehand` + `simplify-polyline` + `kurbo`).
5. **BYOI Icon Pack Pipeline (Desktop + Self-Hosted Web + Container):**
   - Built-in MIT/ISC starter stencils, `catalog/azure-manifest.toml` taxonomy/aliases, click-through-respecting `.zip`/SVG importer with `<defs>` ID namespacing, local `.arcpak` (Linux), IndexedDB (`rexie` on Web), and optional `/packs/index.json` server auto-discovery.
6. **Sandboxed WASM Add-On System & IaC Interop Pipeline:**
   - Versioned plugin ABI (`arc-plugin-abi` — WIT Component Model or versioned JSON/MessagePack over WASM linear memory), capability permissions, crash isolation, and how `addon-iac-arm`, `addon-iac-terraform`, `addon-iac-bicep`, and `addon-interop-diagrams` plug in alongside compound auto-layout & diff re-import.
7. **Visual Export & 3-Part Packaging:**
   - Namespaced vector SVG (`xmlwriter`), 1x–4x PNG (`resvg` + `png`), vector PDF (`krilla` + `krilla-svg`) on both Linux & WASM, plus release pipeline for the native Linux binary, `dist/` static Nginx/Caddy bundle, and minimal pure-Rust static web container.
8. **Phased Milestones (M0–M4):**
   - Strictly following the locked sequence (`M0` spikes + workspace + plugin ABI → `M1` core canvas/snapping/freehand/nesting/BYOI → `M2` orthogonal routing + SVG/PNG/PDF + 3-part packaging → `M3` WASM Add-on Host + ARM/Resource Graph JSON import/export + compound auto-layout & diff re-import → `M4` Terraform, Bicep, Mermaid & Draw.io Add-ons) with explicit acceptance criteria, tests, and 60 FPS performance budgets.
9. **Multi-Agent Governance (`AGENTS.md` / `CLAUDE.md`):**
   - Exact repo rules, crate invariants, verification commands (`cargo test`, `cargo clippy --workspace --all-targets`, `trunk build`), and Antigravity / Claude Code / Codex handoff protocol.

Before finalizing the plan, identify the top 5 technical risks (especially around Linux/WASM parity and SVG rendering) and propose a 1-day prototype spike to de-risk the riskiest assumption first.
```
