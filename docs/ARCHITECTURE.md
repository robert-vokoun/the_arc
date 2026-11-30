# The Arc — Technical Architecture Specification

**Status:** Approved Baseline (v1.0)  
**Date:** 2026-11-29  
**Project Root:** `/data/code/projects/the_arc`  
**Minimum Supported Rust Version (MSRV):** `1.95.0` (verified local toolchain: `1.100.0`)  
**License Model:** Public MIT / Apache-2.0 dual-licensed code; Bring-Your-Own-Icons (BYOI) for proprietary vendor icon packs.

---

## 1. Architectural Principles & Non-Negotiables

1. **100% Pure Rust Core & UI:** Maximize Rust across every layer — desktop UI, WebAssembly UI, SVG rendering, vector/raster/PDF export, spatial indexing, orthogonal routing, IaC parsing, and static container hosting. Zero Node/React/Electron/WebKitGTK dependencies.
2. **Strict Headless Core Separation:** At least 70% of domain logic lives in headless, `wasm32-unknown-unknown`-clean crates (`arc-core`, `arc-geom`, `arc-routing`, `arc-layout`, `arc-assets`, `arc-export`, `arc-plugin-abi`) with **zero** `egui`, `eframe`, `winit`, or blocking OS-filesystem dependencies. Every invariant must be testable via `cargo test` without a GPU or display server.
3. **Hybrid Modularity & Crash Isolation:** The core editor host stays lean and resilient. Independently upgradable capabilities (IaC importers/exporters, auto-layout, linters, diagram interop, and third-party Add-ons) execute as **sandboxed Core-WASM plugins** (`wasm32-unknown-unknown`) running identically on Linux (`wasmtime 51`) and Web (WebAssembly Worker), complemented by optional standalone Linux CLI micro-apps (`arc-cli` over `stdio`/JSON-RPC). A crashing add-on must never corrupt the open document or undo stack.
4. **3-Part Delivery Parity:**
   - **Part 1 — Self-Contained Native Linux Executable:** Single binary (embedded open fonts + MIT/ISC starter icons; no Docker/container runtime required; native Wayland/X11, clipboard, and XDG file portals).
   - **Part 2 — Self-Hosted Static Website:** Pure static `dist/` WASM bundle (`trunk build --release`) deployable onto Nginx, Caddy, or Apache with zero backend required.
   - **Part 3 — Containerized Website:** Minimal non-root pure-Rust `static-web-server` image serving `dist/` with Brotli/Gzip, `application/wasm` MIME, and optional `/packs` and `/addons` volume mounts.
5. **Licensing-Safe Public GitHub Hygiene:** Never commit proprietary Microsoft Azure, M365, Entra, Cisco, AWS, GCP, or scraped draw.io SVG assets into Git. Commit only open-licensed starter icons (Tabler MIT / Lucide ISC / Phosphor MIT) and non-copyrightable taxonomy/alias manifests (`catalog/azure-manifest.toml`).

---

## 2. System Context & Component Diagram

```mermaid
flowchart TB
    subgraph CoreHost["Lean Core Editor Host (Crash-Isolated)"]
        DESKTOP["arc-app-desktop\n(Linux Wayland/X11 Binary + AppImage)"]
        WEB["arc-app-web\n(WASM + IndexedDB + /packs Auto-Discovery)"]
        UI["arc-ui\n(egui_tiles Docking, Palette, Inspector, Tabs)"]
        RENDER["arc-render\n(egui 0.37 Canvas, wgpu 30, Lazy resvg/etagere Atlas)"]
        CORE["arc-core\n(slotmap SceneGraph, Semantic IR, Multi-Page, Undo/Redo, .arc.json)"]
        GEOM["arc-geom + arc-routing\n(rstar R*-Tree, Snapping, Freehand Ink, Boundary-Aware OVG Router)"]
        LAYOUT["arc-layout\n(Compound Hierarchical Auto-Layout + Diff/Re-Import)"]
        ASSETS["arc-assets\n(BYOI .arcpak, ZIP Unpacker, <defs> Namespacer, nucleo Search)"]
        EXPORT["arc-export\n(Vector SVG, 1x–4x PNG, Vector PDF via krilla)"]
        HOST["arc-plugin-host\n(Linux: wasmtime 51 | Web: Browser WebAssembly Worker)"]
    end

    subgraph Addons["Sandboxed WASM Add-Ons (arc-plugin-abi v1 — Independent Upgrades)"]
        A_ARM["addon-iac-arm\n(ARM JSON & Resource Graph)"]
        A_TF["addon-iac-terraform\n(hcl-rs .tf & .tfstate)"]
        A_BICEP["addon-iac-bicep\n(.bicep Parser & Generator)"]
        A_DIAG["addon-interop-diagrams\n(Mermaid, Draw.io XML, PlantUML)"]
        A_EXT["Community / User Add-Ons\n(AWS, GCP, Cisco, WAF Linters)"]
    end

    subgraph MicroApps["Optional Standalone Linux CLI Micro-Apps (stdio / JSON-RPC)"]
        CLI["arc-cli\n(Pack Compiler, Batch SVG/PNG/PDF, Local az/bicep/terraform Bridge)"]
    end

    DESKTOP & WEB --> UI
    UI --> RENDER & CORE & ASSETS & EXPORT & HOST & LAYOUT
    RENDER --> CORE & ASSETS & GEOM
    CORE --> GEOM
    LAYOUT --> CORE & GEOM
    HOST <-->|"Core-WASM Linear Memory Envelope\n(Fuel & Memory Capped)"| A_ARM & A_TF & A_BICEP & A_DIAG & A_EXT
    DESKTOP -.->|"Optional stdio JSON-RPC"| CLI
```

---

## 3. Verified Tech Stack & Crate Pin Sheet

All versions verified against crates.io / docs.rs in [RESEARCH.md](./RESEARCH.md):

| Layer | Crate(s) & Version | Target Scope | Architectural Role |
| :--- | :--- | :--- | :--- |
| **UI & Windowing** | `egui 0.37.0`, `eframe 0.37.0` *(keep default features)*, `egui_tiles 0.18.0`, `wgpu 30.0.2`, `winit 0.30.13`, `rfd 0.17.0` | Linux + WASM | Immediate-mode docking UI (`harfrust` shaping + `fontique` fallback), WebGPU + WebGL2 downlevel fallback, XDG/browser async file dialogs. |
| **SVG & Atlas** | `resvg` (`0.47.x` or `0.50.0` locked in M0 Spike 1), `usvg`, `tiny-skia 0.12.0`, `etagere 0.3.0` | Linux + WASM | Lazy physical-pixel bucket rasterization (`{32,64,128,256,512}`) packed into `2048×2048` RGBA8 atlas pages (`sRGB` premultiplied handoff). |
| **Visual Export** | `xmlwriter 0.1.0`, `png 0.18.1`, `krilla 0.8.2`, `krilla-svg 0.8.1` | Linux + WASM | Streaming namespaced SVG, `1x–4x` high-DPI PNG (via `resvg` of exported SVG), vector PDF enabled on **both** Linux & WASM. *(Note: `svg2pdf` is archived — do NOT use.)* |
| **Core & Math** | `slotmap 1.1.1`, `rstar 0.12.0`, `kurbo 0.13.1`, `pathfinding 4.16.0` *(M0 spike vs `connector-routing 0.1.1`)*, `simplify-polyline 0.5.0`, `perfect_freehand 0.1.1` | Headless (All) | Generational arena, R*-tree spatial culling/hit-test/snap, 2D curves, boundary-aware orthogonal OVG routing, variable-width freehand ink. |
| **Catalog & Storage** | `nucleo-matcher 0.3.1`, `zip 9.8.2` (`deflate-flate2` + `flate2` `rust_backend`), `serde`, `serde_json`, `toml` | Headless (All) | Sub-ms fuzzy search across 800+ icons/aliases, pure-Rust `.zip` pack ingestion, deterministic `.arc.json` serialization. |
| **Add-On Runtime** | `wasmtime 51.0.0` (native-only), `web-sys` / Web Worker (WASM-only) | Target-gated | Sandboxed execution of identical `.wasm` add-on modules on Linux and browsers. |
| **IaC Parsers** | `serde_json` (ARM/Resource Graph/tfstate), `hcl-rs 0.20.0` (Terraform), pure-Rust Bicep parser | Add-on WASM | Cleanly isolated inside `addons/addon-iac-*` crates so core app never links heavy grammar trees. |
| **Platform-Specific** | `arboard 3.7.0` (`cfg(not(wasm32))`), `rexie 0.6.2` + `wasm-bindgen-futures 0.4` (`cfg(wasm32)`) | Target-gated | Native Linux image clipboard (`arboard`); browser IndexedDB autosave & `.arcpak` storage (`rexie`). |
| **Build & Hosting** | `trunk 0.22.0`, `wasm-opt` (Binaryen), `static-web-server` (pure-Rust container) | Tooling / Deploy | Release WASM bundling (`opt-level="s"`, LTO, Brotli) and ~5–15 MB static web server image. |

---

## 4. Cargo Workspace Layout & Dependency Rules

```text
/data/code/projects/the_arc/
├── Cargo.toml                      # Workspace root, shared lints, rust-version = "1.95"
├── AGENTS.md                       # Multi-agent engineering contract
├── CLAUDE.md -> AGENTS.md          # Symlink for Claude Code
├── catalog/
│   ├── starter-pack/               # Bundled MIT/ISC SVGs (Tabler/Lucide/Phosphor)
│   └── azure-manifest.toml         # Official Azure resource_type -> icon slug, aliases, hierarchy hints
├── crates/
│   ├── arc-core/                   # Headless, wasm32-clean
│   ├── arc-geom/                   # Headless, wasm32-clean
│   ├── arc-routing/                # Headless, wasm32-clean
│   ├── arc-layout/                 # Headless, wasm32-clean
│   ├── arc-assets/                 # Headless, wasm32-clean
│   ├── arc-export/                 # Headless, wasm32-clean
│   ├── arc-plugin-abi/             # Shared host/guest ABI types (minimal deps)
│   ├── arc-plugin-host/            # Target-gated wasmtime (native) / Web Worker (wasm32)
│   ├── arc-render/                 # egui 0.37 canvas, atlas cache, camera, overlays
│   ├── arc-ui/                     # Shared egui_tiles workspace, palette, inspector, modals
│   ├── arc-app-desktop/            # Linux native binary (eframe + local packs + stdio IPC)
│   ├── arc-app-web/                # WASM web app (trunk + IndexedDB + /packs auto-discovery)
│   └── arc-cli/                    # Standalone Linux CLI micro-app
├── addons/                         # Compiled individually to wasm32-unknown-unknown
│   ├── addon-iac-arm/
│   ├── addon-iac-terraform/
│   ├── addon-iac-bicep/
│   └── addon-interop-diagrams/
└── deploy/
    ├── Containerfile               # Multi-stage Trunk -> static-web-server
    ├── nginx.conf.example          # Self-hosted Nginx drop-in config
    └── Caddyfile.example           # Self-hosted Caddy drop-in config
```

### Strict Dependency Direction (Enforced by CI & `AGENTS.md`)
- `arc-core` depends **only** on `slotmap`, `serde`, `serde_json`, `thiserror`, `uuid` (no rendering, no `egui`, no `resvg`, no `std::fs`).
- `arc-geom`, `arc-routing`, and `arc-layout` depend only on `arc-core` and pure-math crates (`rstar`, `kurbo`, `pathfinding`, `simplify-polyline`, `perfect_freehand`).
- `arc-assets` and `arc-export` remain headless and `wasm32`-clean (accept `&[u8]` / `&str` rather than file paths).
- `arc-render` owns an `IconRenderer` trait so the `resvg + etagere` backend can later be swapped or augmented with `vello_gpu` on the same `wgpu 30` device without modifying `arc-core` or `arc-ui`.
- `addons/*` depend **only** on `arc-plugin-abi` (never on `arc-ui`, `arc-render`, or `eframe`).

---

## 5. Data Model, Semantic IR & Git-Diffable `.arc.json`

### 5.1 Multi-Page Scene Graph & Semantic Metadata
All maps serialized into `.arc.json` MUST use `BTreeMap` (sorted keys) and deterministic ID ordering so architecture diagrams produce clean, reviewable Git diffs.

```rust
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Document {
    pub schema_version: u32,
    pub metadata: DocumentMetadata,
    pub pages: Vec<Page>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DocumentMetadata {
    pub title: String,
    pub author: Option<String>,
    pub default_canvas_theme: CanvasBackground, // Light | Dark | Transparent
    pub required_packs: Vec<PackRequirement>,   // e.g. ("azure-public", ">=2026.0")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Page {
    pub id: PageId,
    pub name: String,                           // Tab label, e.g. "Hub-Spoke Network"
    pub grid: GridConfig,                       // spacing (default 16.0), visible, snap_enabled
    pub page_guide: Option<PageGuide>,          // Optional A4 | Letter | Slide16x9 frame
    pub layers: Vec<Layer>,                     // Ordered bottom-to-top (includes Sketch layers)
    pub nodes: BTreeMap<NodeId, Node>,
    pub connectors: BTreeMap<EdgeId, Connector>,
    pub strokes: BTreeMap<StrokeId, FreehandStroke>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,                         // IconNode | Boundary(BoundaryKind) | Shape | TextNote
    pub parent: Option<NodeId>,                 // Hierarchical nesting (Subscription -> RG -> VNet -> Subnet)
    pub bounds: Rect64,                         // World-space f64 (top-left origin, Y-down)
    pub z_index: i32,
    pub layer_id: LayerId,
    pub icon_ref: Option<IconRef>,              // (pack_id, icon_slug)
    pub label: String,
    pub style: NodeStyle,
    pub ports: Vec<PortSpec>,                   // 4/8 magnetic anchor points + custom ports
    pub semantic: Option<ResourceMetadata>,     // Powers IaC round-trip & smart diff/re-import
    pub position_locked: bool,                  // True once manually positioned by user
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum BoundaryKind {
    ManagementGroup,
    Subscription,
    ResourceGroup,
    VirtualNetwork,
    Subnet,
    AvailabilityZone,
    Region,
    OnPremises,
    GenericGroup,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ResourceMetadata {
    pub external_key: String,                   // Canonical ID: Azure Resource ID, TF address, or Bicep symbol
    pub provider: String,                       // "azure", "generic", "custom"
    pub resource_type: String,                  // e.g. "Microsoft.Network/virtualNetworks"
    pub region: Option<String>,
    pub sku: Option<String>,
    pub cidr: Option<String>,
    pub tags: BTreeMap<String, String>,
    pub properties: BTreeMap<String, serde_json::Value>,
    pub sync_status: SyncStatus,                // Manual | Synced | OrphanedInIac
}
```

### 5.2 Deterministic Undo/Redo & Future CRDT Readiness
Instead of storing full document snapshots, `arc-core` implements a **reversible Patch / Transaction log**:
- Every mutation emits an atomic `PatchOp` (`InsertNode`, `RemoveNode`, `SetBounds`, `ReparentNode`, `UpdateConnector`, `AddStroke`, `RemoveStroke`, `UpdateMetadata`, `ReorderLayer`).
- Interactive drags and live freehand drawing run inside a `TransactionGuard` that coalesces intermediate frames into **one** undoable entry on pointer-up.
- Each `PatchOp` is serializable and idempotent by stable `NodeId`/`EdgeId`/`StrokeId`, aligning directly with future CRDT synchronization (`loro`/`yrs`) without rewriting the core data model.

---

## 6. Canvas, Snapping, Orthogonal Routing & Freehand Pipeline

### 6.1 Coordinate System & Frustum Culling
- **World Space:** `f64` units (`1.0` world unit = `1.0` logical CSS/egui point at `zoom = 1.0`, top-left origin, Y-down).
- **Camera Transform:** `screen = (world - camera.pan) * camera.zoom + viewport_origin`.
- **Scaling Guardrail:** The canvas allocates **one single `egui::Rect`** (`ui.allocate_rect(...)`), never one `egui::Widget` per diagram element. Visible items are queried via `rstar::RTree::locate_in_envelope_intersecting(viewport_world_aabb)` and rendered via batched `egui::Painter` calls.
- **Hit-Testing Priority:** `1. Resize/Bend Handles` → `2. Magnetic Ports` → `3. Freehand Strokes (polyline distance)` → `4. Connectors (segment distance)` → `5. Leaf Nodes (highest z-index)` → `6. Nested Boundaries (deepest hierarchy / smallest area)`.

### 6.2 Snapping & Smart Alignment Guides
- **Defaults:** Grid snap + smart object alignment guides (left/center/right, top/middle/bottom, equal-spacing distribution) are **ON by default**.
- **Override:** Holding `Alt` temporarily disables all snapping for pixel-free placement.
- **Auto-Parenting:** Dropping a node whose center lies inside a compatible `Boundary` box automatically updates `node.parent` (highlighting the target boundary border during drag). Moving a parent boundary translates its entire subtree atomically.

### 6.3 Boundary-Aware Orthogonal Connector Routing (`arc-routing`)
- **Algorithm:** Exact-integer quantized Orthogonal Visibility Graph (OVG) / Hanan Grid + A* search (`pathfinding 4.16.0`, benchmarked against `connector-routing 0.1.1` in M0 Spike 2) + parallel-channel segment nudging.
- **Cost Function:** `manhattan_length + bend_penalty * bends + crossing_penalty * crossings - stub_alignment_bonus`.
- **Azure Nesting Exemption (Critical):** Ancestor boundaries (`Subscription`, `RG`, `VNet`, `Subnet`) containing either the source or target endpoint are **excluded from solid obstacles** so connectors enter/exit VNets and Subnets cleanly while still routing around sibling/unrelated leaf icons.
- **Interactive Budget:** During active node drag, reroute only incident connectors within a `16 ms` frame budget; fall back to fast L/Z preview stubs if an extreme multi-selection drag exceeds budget, then refine with full OVG on pointer-up.

### 6.4 Freehand Sketch & Annotation Pipeline
- **Tools (v1):** Pen, Highlighter (translucent multiply/alpha stroke), Freehand Arrow (automatic arrowhead tangent from final smoothed segment), Eraser (stroke-hit removal), and Select/Move/Delete on toggleable Sketch Layers.
- **Pressure Handling:**
  - **Web (`wasm32`):** Uses real W3C `PointerEvent.pressure` when stylus input is detected.
  - **Linux (`winit 0.30.13`):** Falls back automatically to **velocity-simulated variable width** (`perfect_freehand 0.1.1` `simulate_pressure: true`) since `winit 0.30.x` does not yet expose Wayland `zwp_tablet_v2` pressure.
- **Storage & Export:** Raw pointer input → `1.5 px` screen jitter filter → live `perfect_freehand` outline preview → pointer-up `simplify-polyline 0.5.0` RDP simplification + `kurbo 0.13.1` Bézier fitting stored compactly in `.arc.json` and exported as crisp `<path>` elements in SVG/PDF.

---

## 7. Universal BYOI Icon Pack & SVG Rendering Pipeline

### 7.1 Pack Sources & Licensing Compliance
| Pack Tier | Source | Distribution | Storage Location |
| :--- | :--- | :--- | :--- |
| **1. Built-In Starter Pack** | Tabler (MIT), Lucide (ISC), Phosphor (MIT) + parametric Azure boundary boxes | Embedded via `include_bytes!` in binary & WASM | Compiled into app |
| **2. Official Azure / M365 / Cisco / Custom User Packs** | User downloads official `.zip` (after accepting vendor terms) or selects custom SVGs | User drag-and-drop into Desktop/Web UI, or `arc-cli import-pack` | Linux: `~/.local/share/the_arc/packs/*.arcpak`<br>Web: IndexedDB (`rexie 0.6.2`) |
| **3. Self-Hosted / Container Pre-Provisioned Packs** | Admin places licensed `.arcpak` or `.zip` + generated `index.json` on mounted server volume | Optional HTTP fetch of `/packs/index.json` on Web boot | Server volume `/srv/public/packs/` (never committed to GitHub) |

### 7.2 Ingestion Normalization & `<defs>` ID Namespacing
Official Microsoft Azure SVGs follow `Azure_Public_Service_Icons/Icons/<category>/{5-digit-ID}-icon-service-{ServiceName}.svg` and repeatedly reuse generic `<defs>` gradient IDs (`id="a"`, `id="linear-gradient"`).
1. **Unpack:** Pure-Rust `zip 9.8.2` (`deflate-flate2` + `flate2` `rust_backend`) works identically on Linux and WASM.
2. **Namespace:** Every `id="..."`, `url(#...)`, `href="#..."`, and `xlink:href="#..."` inside an icon SVG is deterministically prefixed with its pack+icon hash (e.g., `arc_az00046_a`). Visual pixels remain 100% identical (respecting vendor "do not modify appearance" terms).
3. **Taxonomy Match:** Match ingested SVGs against `catalog/azure-manifest.toml` to populate categories, search aliases (`"aks"`, `"apim"`, `"agw"`, `"kv"`, `"nsg"`), and `Microsoft.*/*` resource-type mappings for IaC auto-icon assignment.
4. **Search Index:** `nucleo-matcher 0.3.1` searches 800+ icons + aliases in `< 0.5 ms` per keystroke.

### 7.3 Lazy Quantized GPU Texture Atlas (`arc-render`)
- **Startup:** Parse only pack manifests (`< 50 ms`, `< 1 MB` RAM). Never rasterize unused icons at boot.
- **Bucketed Rasterization:** Compute physical pixel target `px = (logical_size * camera.zoom * ctx.pixels_per_point()).ceil()`, quantize to `{32, 64, 128, 256, 512}`, pack into `2048×2048` RGBA8 atlas pages via `etagere 0.3.0` (respecting WebGL2 `MAX_TEXTURE_SIZE`), with LRU eviction.
- **Zero-Hitch Zooming:** While zooming, draw the nearest already-cached bucket with linear filtering and rasterize at most `N` (2–6) upgraded buckets per frame. Pass `tiny-skia::Pixmap::data()` straight into `egui::ColorImage::from_rgba_premultiplied` (zero alpha premultiplication overhead, zero halo artifacts).

---

## 8. Sandboxed WASM Add-On System & IaC Visualization Pipeline

### 8.1 Core-WASM Add-On ABI (`arc-plugin-abi`)
Every add-on compiles to `wasm32-unknown-unknown` with **zero ambient host permissions** (no filesystem, no network, no environment variables). Both Linux (`wasmtime 51.0.0`) and Web (dedicated Web Worker running `WebAssembly.instantiate`) load the **exact same `.wasm` file**:

```rust
// Guest exports (implemented by every add-on via arc-plugin-abi macros):
//   arc_abi_version() -> u32          // Must equal 1
//   arc_alloc(len: u32) -> u32        // Allocate buffer in guest linear memory
//   arc_free(ptr: u32, len: u32)      // Free buffer
//   arc_manifest() -> u64             // Returns packed (ptr << 32) | len of JSON PluginManifest
//   arc_invoke(ptr: u32, len: u32) -> u64 // Accepts JSON/MsgPack PluginRequest -> PluginResponse

#[derive(Serialize, Deserialize)]
pub enum PluginRequest {
    ImportToTopology { format: String, files: BTreeMap<String, String> },
    ExportFromDocument { format: String, document: Document },
    ComputeLayout { page: Page, existing_positions: BTreeMap<String, Rect64> },
    LintDocument { document: Document },
}

#[derive(Serialize, Deserialize)]
pub enum PluginResponse {
    TopologyIr(TopologyGraph),
    ExportedFiles(BTreeMap<String, String>),
    LayoutPatch(Vec<BoundsUpdate>),
    Diagnostics(Vec<LintDiagnostic>),
    Error { code: String, message: String },
}
```

### 8.2 Crash Isolation & Security Limits
- **Fuel / Time Limits:** `wasmtime` fuel metering on Linux; Worker watchdog timeout (`10 s` default) on Web.
- **Memory Cap:** `64 MB` default linear memory cap per invocation (`StoreLimits` on Linux; capped `WebAssembly.Memory` on Web).
- **Transaction Safety:** The host validates every `PluginResponse` before applying a single atomic undoable transaction to `arc-core`. An add-on panic, infinite loop, or invalid JSON surfaces cleanly in the Add-On Status toast without losing user state.
- **Optional Linux CLI Micro-App Bridge (`arc-cli`):** For desktop users who want local `az graph query`, `bicep build`, or `terraform show -json`, `arc-app-desktop` can optionally invoke `arc-cli` as a separate subprocess over `stdio` JSON-RPC — keeping OS command execution completely isolated outside the core editor binary.

### 8.3 IaC Import/Export & Smart Diff/Re-Import Flow
```mermaid
sequenceDiagram
    participant User
    participant Host as Core Host (arc-core + arc-layout)
    participant Addon as Sandboxed WASM Add-On (ARM / TF / Bicep)

    User->>Host: Import IaC files (.json / .tf / .tfstate / .bicep)
    Host->>Addon: arc_invoke(ImportToTopology { files })
    Addon-->>Host: TopologyIr (resources, parent hierarchy, dependencies, external_keys)
    Host->>Host: Map resource_type -> IconRef via azure-manifest.toml
    alt Existing Diagram (Re-Import Diff)
        Host->>Host: Match by semantic.external_key
        Host->>Host: Keep manual (x, y) on unchanged nodes; mark removed as OrphanedInIac
        Host->>Host: Run localized compound placement ONLY for new nodes
    else Fresh Diagram
        Host->>Host: Run full Hierarchical Compound Layout (Sub -> RG -> VNet -> Subnet -> Nodes)
    end
    Host->>Host: Run Boundary-Aware Orthogonal Router (arc-routing)
    Host-->>User: Atomic undoable update + Diff Review summary
```

---

## 9. Visual Exports & 3-Part Packaging Architecture

### 9.1 Visual Exports (`arc-export`) — Identical on Linux & WASM
1. **Clean Vector SVG (`xmlwriter 0.1.0`):** Semantic `<g>` layers (`boundaries`, `connectors`, `nodes`, `labels`, `sketch`). Deduplicates each used icon once inside `<defs><g id="icon_<hash>">` (already ID-namespaced) and places instances via `<use href="#icon_<hash>"/>`. Embeds bundled subsetted fonts for deterministic text metrics.
2. **High-DPI PNG (`1x`, `2x`, `3x`, `4x`):** Rasterizes the exact generated SVG through `resvg` + `tiny-skia 0.12.0` + `png 0.18.1` — guaranteeing 100% visual parity between SVG and PNG exports on both Linux and WASM.
3. **Vector PDF (`krilla 0.8.2` + `krilla-svg 0.8.1`):** Enabled by default on **both** Linux native and Web WASM. Converts the exported vector SVG to a multi-page vector PDF (one PDF page per diagram tab, or active page only). *(M0 Spike 1 locks whether `resvg` aligns on `0.47.x` or `0.50.0` to optimize Brotli WASM size.)*
4. **Browser Save UX (`rfd 0.17.0`):** All Web pick/save calls spawn synchronously inside the direct UI click handler turn to preserve browser transient user activation; IndexedDB provides continuous local autosave while Save/Export triggers clean file downloads.

### 9.2 3-Part Release Deliverables
1. **Part 1 — Native Linux Desktop (`arc-app-desktop`):**
   - `cargo build --release -p arc-app-desktop` → single self-contained binary (embedded fonts + MIT/ISC starter icons) + optional `.AppImage` artifact.
   - Local data dirs follow XDG Base Directory spec: `~/.local/share/the_arc/packs/` and `~/.local/share/the_arc/addons/`.
2. **Part 2 — Self-Hosted Static Website (`arc-app-web`):**
   - `trunk build --release` (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `wasm-opt -Os`, pre-compressed `.br` & `.gz`).
   - Packaged as `the-arc-web-static.tar.gz` with ready-to-use `deploy/nginx.conf.example` and `deploy/Caddyfile.example` (setting `application/wasm` MIME, immutable hashed asset caching, and optional `/packs/` & `/addons/` directories).
3. **Part 3 — Containerized Website (`deploy/Containerfile`):**
   - Multi-stage build: Rust+Trunk builder stage → minimal non-root pure-Rust **`static-web-server`** (~5–15 MB final image).
   - Serves `/srv/public` on port `8080`, supports Brotli/Gzip, SPA fallback, and bind-mounting `/srv/public/packs` and `/srv/public/addons` for zero-rebuild corporate icon/add-on provisioning.

---

## 10. Top 5 Technical Risks & Mitigations

| # | Risk | Severity | Concrete Mitigation |
| :--- | :--- | :--- | :--- |
| **1** | **WASM Size Bloat from `krilla-svg 0.8.1` (`resvg 0.47` + `0.50` duplication)** | High | Benchmark both `resvg 0.47` unified vs. `0.50` dual-crate builds in M0 Spike 1; enforce Brotli `.wasm` size budget (`< 3.5 MB` compressed) in CI. |
| **2** | **Linux Browser WebGL2 Downlevel Failures** | High | Always configure `wgpu::Limits::downlevel_webgl2_defaults()` on `wasm32`, cap atlas pages at `2048×2048`, and verify live on Linux Firefox Stable + Chrome in M0 & M2. |
| **3** | **Interactive Routing Lag on 500–2,000 Node Azure Diagrams** | Medium-High | Benchmark `connector-routing 0.1.1` vs. custom `pathfinding 4.16` in M0 Spike 2; route only incident edges during drag within a `16 ms` frame budget, deferring global nudging to pointer-up. |
| **4** | **Azure SVG `<defs>` Collisions & Outlier SVG Features** | Medium | Run automated `arc-cli` parse/render audit over the full official Microsoft Azure `.zip` in M0 Spike 3; enforce deterministic ID namespacing in both ingestion and composite SVG export. |
| **5** | **Cross-Platform Font Drift (Linux System Fonts vs. WASM Sandbox)** | Medium | Bundle 2 lightweight open fonts (subsetted Inter + JetBrains Mono) into both desktop and WASM builds and pass them explicitly to `egui`, `usvg`, and `krilla` so diagram text wrapping never shifts between Linux, Web, and PDF exports. |
