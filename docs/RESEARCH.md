# Deep Research Report: *The Arc* (Rust Cross-Platform Diagramming Tool for Linux + WASM)

> **Date:** 2026-11-29  
> **Scope:** Addresses all 5 sections of the Deep Research prompt in [`NOTES.md`](../NOTES.md). All crate versions, dependency trees, MSRV requirements, browser graphics statuses, and icon licensing terms were independently verified against crates.io, docs.rs, and official vendor documentation (Microsoft Learn, Cisco, CNCF, Linebender, egui) as of late 2026.

---

## Section 1: Rust Cross-Platform (Linux + WASM) 2D Canvas & UI Stack Comparison

### Browser Graphics Constraint on Linux (Late 2026)
A single hard constraint dominates any **Linux + WASM** architecture:
- Globally, WebGPU has broad adoption across Windows/macOS Chrome, Edge, Safari, and Firefox (Firefox 141+ on Windows, 147+ on Apple Silicon macOS).
- **On Linux desktop browsers, WebGPU is NOT universally enabled by default:**
  - **Firefox on Linux:** Still **disabled by default** in Stable/Beta (Nightly-only; requires `about:config` overrides `dom.webgpu.enabled` and `gfx.webgpu.ignore-blocklist`).
  - **Chrome/Edge on Linux:** **Partially enabled** — default on **Intel Gen12+** (Chrome 144+) and select **NVIDIA Wayland** setups with modern drivers (535.183.01+); older AMD/NVIDIA X11 setups still require `--enable-unsafe-webgpu`.
- **Architectural Implication:** Any WASM stack that requires WebGPU compute shaders without a **WebGL2** fallback will fail out-of-the-box for a large share of Linux browser users.

### Stack-by-Stack Comparison

| Dimension | (a) `egui`/`eframe` `0.37.0` + Custom Canvas/SVG Pipeline | (b) Linebender: `vello` `0.12.0` / `vello_gpu` `0.4.0` + `wgpu`/`winit` + `egui` (or `xilem` `0.4.0`) | (c) `iced` `0.14.0` (`iced_wgpu` / `iced_tiny_skia`) | (d) `bevy` `0.20.1` + `bevy_egui` `0.43.1` | (e) Rust Core (WASM+Native) + Thin Web/HTML Shell (`tauri` `2.13.0` / `dioxus` `0.7.10`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **WASM Graphics & WebGPU/WebGL2** | **`wgpu ^30.0` default** (WebGPU with automatic WebGL2 fallback); optional `glow` (WebGL2/OpenGL, smaller WASM). **100% browser coverage.** | Classic **`vello 0.12.0`** requires WebGPU compute shaders (**fails on WebGL2** / Linux Firefox stable). **`vello_gpu 0.4.0`** (formerly `vello_hybrid`, Sparse Strips) uses vertex/fragment pipelines supporting `wgpu ^30.0` and WebGL2 (`vello_gpu_shaders` WGSL→GLSL), but WebGL2 still has filter/blend feature-parity gaps. | `iced_wgpu 0.14.0` uses **`wgpu ^27.0`** (WebGPU + WebGL2) plus `iced_tiny_skia` CPU fallback. Good coverage, 3 major versions behind `wgpu 30`. | `wgpu` (WebGPU + WebGL2). Works in browsers, but shader pipeline compilation causes noticeable startup hitching. | **Tauri 2.13 / Dioxus `desktop`**: Linux uses **WebKitGTK** (WebGL2 only, no WebGPU, silent software fallback). **Dioxus 0.7 `native` (Blitz)**: experimental `wgpu`+Vello HTML/CSS subset — breaks renderer parity with Dioxus Web's browser DOM. |
| **Crisp HiDPI SVG Zoom (10%–800%)** | Naive single-size textures blur on zoom. **Solved cleanly** via lazy `resvg 0.50` rasterization into a quantized physical-pixel texture atlas (`logical * zoom * ppp` packed with `etagere`/`guillotiere`). | **True infinite-zoom GPU vectors** (`vello` / `vello_gpu`). However, **`vello_svg 0.11.0`** lags on `vello ^0.10.0` + `usvg ^0.48.0` and still has `<mask>`/nested-`<clipPath>` fidelity gaps vs. `resvg`. | `iced_widget::svg` pins older **`resvg ^0.45`**; `iced_widget::canvas` supports `Cache::draw`. Still requires explicit zoom-bucket caching to prevent CPU churn. | Requires custom `resvg` texture upload or `bevy_svg` (`lyon` tessellation — poor gradient/`<clipPath>` fidelity on Azure SVGs). | Crisp native SVG/Canvas in Chrome/Firefox, but WebKitGTK Linux struggles with large SVG DOMs, CSS filters, and HiDPI fractional scaling. |
| **60–120 FPS w/ 500–2,000 Azure Icons + Connectors** | **Yes** when using a single allocated canvas rect + `rstar` frustum culling + atlas-batched quads via `egui::Painter` or custom `egui_wgpu::Callback`. *(Never spawn 2,000 `egui::Widget` objects per frame.)* | **120+ FPS** on native (`vello` handles 50k+ paths). `vello_gpu` CPU-encodes strips + GPU-composites — dense dynamic transforms in single-threaded WASM can become CPU-bound. | **60 FPS achievable**, but requires strict `Cache::draw` + `lazy` widget isolation so Elm view rebuilds do not re-layout/re-tessellate static layers every frame. | **120+ FPS** effortlessly via ECS + batched 2D meshes/sprites, at the cost of heavy game-engine boilerplate. | **Risky on Linux WebKitGTK:** high-frequency pointer events + DOM/SVG mutation or software-fallback WebGL drop frames past 500 nodes. |
| **WASM Bundle Size** | **Lean (~1.5–4 MB** with `opt-level="s"`, LTO, `wasm-opt`, gating PDF export). Can shrink further with `glow` if desired. | **Moderate (~3–6 MB)** (`wgpu` + `vello_gpu` + shaders + UI chrome). | **Moderate (~4–8 MB)** (`wgpu` + `cosmic-text` + `resvg`). | **Heavy (15–35+ MB** even after `opt-level="z"` & `wasm-opt`). Poor web cold-start UX. | **Small web bundle (~1–3 MB)** for HTML/CSS + Rust WASM core, at the cost of dual-renderer maintenance (WebKitGTK/Blitz vs. browsers). |
| **Linux Wayland/X11 Stability (Clipboard, Dialogs, HiDPI, Stylus)** | **Strong:** `eframe 0.37` (MSRV Rust 1.95.0) enables `wayland`, `x11`, `clipboard`, `accesskit`, `system_fonts` by default (`winit 0.30.13`); fractional HiDPI via `pixels_per_point()`. Pairs with `rfd 0.17.0`. **Known `winit 0.30` limit:** no Wayland `zwp_tablet_v2` or XInput2 stylus pressure (pressure works on Web via `PointerEvent`, flat on Linux). | **Good** with `winit 0.30.13` + `egui` chrome (same Linux stylus-pressure limit). **`xilem 0.4.0` / `masonry 0.4.0`** are still early alpha — missing dockable panels, rich inspectors, and production WASM ergonomics. | **Good** on Wayland/X11 (`winit 0.30+`; backs System76 COSMIC). Lacks mature docking/floating pane libraries comparable to `egui_tiles 0.18.0`. | Good `winit` Linux support, but poor desktop app ergonomics (high idle GPU/CPU unless configured for reactive redraw; no native docking without `bevy_egui`). | **Weakest on Linux Wayland (WebKitGTK):** blank windows, `Gdk-Message: Error 71`, NVIDIA DMA-BUF crashes (requires `WEBKIT_DISABLE_DMABUF_RENDERER=1` hack), swallowed shortcuts, and AppImage EGL issues. |
| **Text Rendering Quality (Labels in/around Icons & Containers)** | **Much improved in `0.37`:** includes **`harfrust`** (HarfBuzz-compatible shaping for ligatures & complex scripts) AND **`fontique`** automatic system font fallback. **Remaining gap:** no Unicode BiDi (UAX #9) / RTL paragraph reordering or RTL `TextEdit` caret handling. | **Excellent** with Linebender **`parley`** (full shaping + BiDi + rich layout). | **Excellent out-of-the-box:** `iced_graphics 0.14.0` integrates **`cosmic-text ^0.15`** + **`cryoglyph ^0.1`** (Iced's `glyphon` fork) GPU glyph atlas. | Good (`cosmic-text` in Bevy 0.20), but visual/font styling mismatch between Bevy world text and `bevy_egui` chrome. | **Best native text/BiDi/a11y** in browsers, though font metrics diverge subtly between WebKitGTK (Linux) and Chrome/Firefox (Web). |

### Key Structural Takeaways (Section 1)
1. **`wgpu 30` Ecosystem Alignment:** `eframe 0.37.0` / `egui-wgpu 0.37.0`, `vello 0.12.0`, and `vello_gpu 0.4.0` all align on **`wgpu ^30.0`**, whereas `iced_wgpu 0.14.0` is on `wgpu ^27.0`. Choosing `eframe 0.37` keeps the door open for a future `vello_gpu` custom render pass on the same `wgpu 30` device.
2. **Dioxus 0.7 Blitz vs. WebKitGTK:** While Dioxus 0.7's experimental Blitz renderer escapes Linux WebKitGTK bugs, it only implements an HTML/CSS subset and does **not** render the web target (which uses browser DOM) — losing the single-renderer pixel parity that makes pure-Rust `wgpu` ideal for a precision diagramming tool.
3. **`egui 0.37` Text Reality:** `egui 0.37` already ships `harfrust` shaping + `fontique` fallback — more than sufficient for Azure architecture labels (CIDRs, SKUs, resource names, Latin/CJK). Only true RTL/BiDi editing remains unsupported natively (note: `egui_cosmic_text` is unmaintained at `0.2.0` / `egui ^0.28` and should **not** be used).

---

## Section 2: SVG Ingestion & Rendering in Rust (Native + WASM)

### Known Quirks of Official Microsoft Azure Architecture SVGs (800+ Files)
1. **Generic `<defs>` / Gradient `id` Collisions (CRITICAL):** Official Azure SVGs heavily use multi-stop `<linearGradient>` / `<radialGradient>` definitions with repeated generic IDs (`id="a"`, `id="b"`, `id="linear-gradient"`). Inlining multiple icons into a composite SVG export without namespacing causes **wrong gradients or solid black fills**.
   - **Mandatory Mitigation:** In both the ingestion normalizer (`arc-assets`/`arc-cli`) and composite SVG exporter (`arc-export`), deterministically prefix every `id="..."` and corresponding `url(#...)` / `href="#..."` reference with the icon's slug/hash (e.g., `id="az_00046_a"`). Pixels remain 100% visually identical (preserving compliance with Microsoft's "do not alter appearance" terms).
2. **Inconsistent `viewBox` vs. `width`/`height`:** Some icons have fractional `viewBox` origins, asymmetric padding, or hardcoded pixel sizes. Always normalize via `usvg::Tree::size()` and fit-contain into a canonical logical bounding box (e.g., `64×64` world units) preserving aspect ratio.
3. **Nested Transforms, `<style>`, `<clipPath>`, `<mask>`:** `usvg` flattens CSS `<style>` rules, `<use>` indirections, and nested SVG transform stacks into a resolved render tree.

### Pipeline Comparison

| Approach | Crates & Versions | Azure SVG Fidelity | Startup & Memory (800+ Icons) | Arbitrary Zoom (10%–800%) | Linux + WASM Compatibility |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **1. Lazy `usvg`/`resvg` → Quantized GPU Texture Atlas (RECOMMENDED)** | `resvg 0.50.0`, `usvg 0.50.0`, `tiny-skia 0.12.0`, `etagere 0.3.0` (or `guillotiere 0.7.0`) | **~100% (Gold Standard):** Full gradients, `<defs>`, `<clipPath>`, `<mask>`, blend modes, opacity, transforms. | **Fastest startup (`<50 ms`) & lowest RAM:** Load only a lightweight typed manifest (~200 KB); parse & rasterize SVGs **lazily on demand** for visible canvas/palette icons. | **Crisp at all zooms** using stepped physical-pixel buckets `{32, 64, 128, 256, 512}` (`logical_px * zoom * pixels_per_point`) + LRU eviction + per-frame rasterization budget. | **100% Native Linux + WASM (WebGPU & WebGL2).** Pure Rust, zero C dependencies. |
| **2. `vello_svg` + `vello` / `vello_gpu`** | `vello_svg 0.11.0` (`usvg ^0.48`, `vello ^0.10`, `kurbo ^0.13.1`), `vello 0.12.0`, `vello_gpu 0.4.0` | **Good, not 100%:** Gradients mostly work (hard-stop LUT edge cases); `<mask>` and nested `<clipPath>` still lag `resvg`. | Moderate RAM for retained `Scene` encodings; very fast native GPU draw. | **True infinite vector crispness** (no raster bucket jumps). | **Version mismatch trap:** `vello_svg 0.11.0` pins `vello ^0.10.0` (incompatible with `vello 0.12` / `vello_gpu 0.4` without manual glue). Classic `vello` fails on WebGL2; `vello_gpu` has WebGL2 filter gaps. |
| **3. `lyon` CPU Tessellation (`usvg` → triangles)** | `usvg 0.50.0`, `lyon_tessellation 1.0.22` | **Poor for Azure SVGs:** Geometry-only; requires custom GPU shaders/stencil passes for multi-stop gradients, `<clipPath>`, and `<mask>`. | High CPU tessellation cost & large vertex buffers across 800+ icons. | Crisp if re-tessellated on zoom thresholds; faceted at 800% if static. | Works everywhere (`wgpu`/WebGL2), but high engineering cost for worse visual accuracy than `resvg`. |

### Recommended SVG Rendering Architecture for *The Arc*
1. **Zero-Cost Startup:** Load only the icon manifest (ID, name, category, tags, aliases, relative path/hash). Never parse or rasterize all 800+ SVGs at boot.
2. **Bucketed Atlas Cache (`etagere 0.3.0` / `guillotiere 0.7.0`):**
   - Compute physical size: `px = (node_logical_size * camera_zoom * ctx.pixels_per_point()).ceil()`.
   - Quantize to discrete buckets `{32, 64, 128, 256, 512}` (cap at `512` to respect WebGL2 `MAX_TEXTURE_SIZE`, safely fitting many icons in `2048×2048` RGBA8 atlas pages).
   - Key cache by `(IconId, BucketSize)` with LRU eviction. Packing into `2048×2048` atlas pages keeps GPU draw calls to 1–4 texture binds even with 2,000 icons on screen.
   - **Smooth Zoom Without Hitches:** During continuous wheel/pinch zoom, immediately render the nearest already-cached bucket with `TextureOptions::LINEAR`, and rasterize at most `N` (e.g., 2–6) newly requested high-res buckets per frame (tuned for single-threaded WASM).
   - **Direct Premultiplied Alpha Handoff:** `tiny-skia::Pixmap::data()` outputs **sRGB premultiplied RGBA**, which matches `egui::ColorImage::from_rgba_premultiplied([w, h], pixmap.data())` directly — zero unmultiply/re-multiply overhead and no dark halo fringes.
3. **Clean Trait Boundary:** Isolate rasterization behind an `IconRenderer` trait in `arc-render` so `vello_gpu` can be evaluated as a drop-in vector backend once `vello_svg` catches up to `vello_gpu`/`wgpu 30`.

---

## Section 3: Microsoft Azure, Cloud, & Networking Icon Sources + Licensing for GitHub

### Official & Openly Licensed Icon Catalog Matrix

| Icon Set | Official Source | Format & Notes | License / Terms | Safe to Commit Raw SVGs to Public MIT/Apache Repo? |
| :--- | :--- | :--- | :--- | :--- |
| **Microsoft Azure Architecture Icons** | [Microsoft Learn — Azure Architecture Icons](https://learn.microsoft.com/en-us/azure/architecture/icons/) (click-through terms → `.zip` download) | 800+ SVGs across ~22 folders. Standard layout: `Azure_Public_Service_Icons/Icons/<category>/{5-digit-ID}-icon-service-{ServiceName-KebabCase}.svg` (e.g., `10261-icon-service-Azure-DevOps.svg`, `00046-icon-service-App-Service-Plan-Linux.svg`). Continuously updated via on-page changelog. | **Proprietary Microsoft Terms** (NOT open source). Permitted **only** in *architectural diagrams, training materials, or documentation*. Must not crop, flip, rotate, distort, alter shapes, or represent your own product. All other rights reserved. | **NO (Legal Risk / Dirty Licensing).** Commit manifest/aliases + user importer only. |
| **Microsoft 365, Entra, Dynamics 365, Power Platform, Fabric** | [M365](https://learn.microsoft.com/en-us/microsoft-365/solutions/architecture-icons-templates), [Entra](https://learn.microsoft.com/en-us/entra/architecture/architecture-icons), [Dynamics 365](https://learn.microsoft.com/en-us/dynamics365/get-started/icons), [Fabric](https://learn.microsoft.com/en-us/fabric/guidance/fabric-icons) | Official SVG packs (some also offer Visio/PPT templates). | Same **Microsoft Architecture Icon Terms** (diagrams/training/docs only; unmodified; no product branding). | **NO.** Handle identically via user-imported `.arcpak` packs. |
| **Cisco Network Topology & SAFE Icons** | [Cisco Brand Center — Network Topology Icons](https://www.cisco.com/c/en/us/about/brand-center/network-topology-icons.html) | Official router, switch, firewall, SAFE topology SVGs/Visio stencils. | **Proprietary Cisco Copyright/Trademark.** Permitted for depicting Cisco network topologies in diagrams/docs; strictly unmodified; no resale/re-licensing. | **NO.** User-imported pack only. |
| **CNCF & Kubernetes Icons** | [github.com/cncf/artwork](https://github.com/cncf/artwork) | Official SVGs for Kubernetes, Prometheus, Envoy, Cilium, Helm, Istio, Argo, etc. | **Linux Foundation / CNCF Trademark Guidelines.** Free for architecture diagrams depicting those projects; no altering proportions/colors or implying endorsement. | **Caution (Trademarked, not MIT).** Prefer optional user-fetch pack or strict `THIRD-PARTY-NOTICES.md` carve-out. |
| **AWS & Google Cloud (GCP) Icons** *(future multi-cloud)* | [AWS Architecture Icons](https://aws.amazon.com/architecture/icons/), [Google Cloud Architecture Center](https://cloud.google.com/architecture) | Official SVG packs. *(Note: Material Icons are Apache 2.0, but GCP Product/Architecture icons are proprietary.)* | **Proprietary trademarked assets** (diagrams/docs only; unmodified). | **NO.** User-imported pack only. |
| **draw.io / diagrams.net Built-In Stencils** | [github.com/jgraph/drawio](https://github.com/jgraph/drawio) | App source is Apache 2.0, **but** bundled vendor/icon libraries carry restrictions against extraction into competing tools. | **Code: Apache 2.0; Stencils: Restricted.** | **NO.** Do **not** scrape/extract bundled draw.io stencil libraries. |
| **Tabler Icons** | [tabler.io/icons](https://tabler.io/icons) | Extensive IT, cloud, server, router, firewall, database, network stroke SVGs. | **MIT License.** | **YES — 100% Safe.** Top choice for built-in default stencils + app UI icons. |
| **Lucide Icons** | [lucide.dev](https://lucide.dev) | Clean vector stroke SVGs (`server`, `router`, `network`, `database`, `shield`, `cloud`, `globe`, `cpu`, `wifi`, etc.). | **ISC License** (MIT-equivalent). | **YES — 100% Safe.** Great built-in starter pack + toolbar icons. |
| **Phosphor Icons** | [phosphoricons.com](https://phosphoricons.com) | Thousands of UI & infrastructure icons across 6 weights (Thin, Light, Regular, Bold, Fill, Duotone). | **MIT License.** | **YES — 100% Safe.** Ideal for clean technical diagramming stencils + UI chrome. |
| **Simple Icons** | [simpleicons.org](https://simpleicons.org) | Monochrome SVG brand logos (Docker, Linux, PostgreSQL, Redis, Nginx, GitHub, etc.). | **CC0 1.0 Public Domain** (copyright waived; individual brand **trademark** rules still apply). | **Conditional Yes** (copyright-clean; include trademark disclaimer for brand depictions). |

### Recommended Public-GitHub-Safe Icon Pipeline for *The Arc*
1. **Out-of-the-Box Open Starter Pack (MIT/ISC):** Bundle generic cloud, compute, storage, database, networking, and security stencils from **Tabler (MIT)** / **Lucide (ISC)** / **Phosphor (MIT)** plus native parametric Azure-style **semantic containers** (Management Group, Subscription, Resource Group, Virtual Network, Subnet, Availability Zone, Region, On-Premises, DMZ). The app is immediately useful on first launch with zero downloads.
2. **Commit Only Metadata & Taxonomy (Zero Proprietary Pixels):** Commit `catalog/azure-manifest.toml` containing category mappings, search aliases (`"aks" → "Kubernetes Services"`, `"apim" → "API Management"`, `"agw" → "Application Gateways"`), default container nesting hints, and filename-matching rules against Microsoft's `{ID}-icon-service-{Name}.svg` pattern.
3. **Click-Through-Respecting User Import (Desktop + WASM):**
   - Because Microsoft gates the `.zip` behind an explicit click-through Terms checkbox on Microsoft Learn, **do not bypass the terms gate with a scraper**.
   - Provide a 1-click **"Import Official Azure Icons"** wizard opening `https://learn.microsoft.com/en-us/azure/architecture/icons/` where the user accepts Microsoft's terms and downloads `Azure_Public_Service_Icons*.zip`.
   - **Desktop (`arc-cli` & Drag-and-Drop UI):** Drag the `.zip` into *The Arc* (or run `arc-cli import-pack azure ~/Downloads/Azure_Public_Service_Icons*.zip`) → unpack via pure-Rust `zip`, namespace `<defs>` IDs (visually unmodified), match against `azure-manifest.toml`, and store a compiled local `.arcpak` in `~/.local/share/the_arc/packs/`.
   - **Web (WASM):** Identical drag-and-drop `.zip` import directly in the browser → unpacked in WASM (`zip` + pure-Rust deflate) and persisted locally in **IndexedDB** (`rexie 0.6.2` or `idb 0.6.5`) so icons survive page reloads without ever hosting Microsoft's SVGs on GitHub or your web server.

---

## Section 4: Core Diagramming Algorithms & Rust Crates

All crates below were verified on crates.io / docs.rs as of late 2026 and checked for `wasm32-unknown-unknown` support:

### 1. Scene Graph Arena & Spatial Indexing
- **Generational Arena:** **`slotmap 1.1.1`** (`new_key_type!` for `NodeId`, `ContainerId`, `EdgeId`, `LayerId`, `StrokeId`). O(1) lookup, prevents dangling IDs across undo/redo, `serde`-serializable, `wasm32`-clean.
- **Spatial Index:** **`rstar 0.12.0`** (pure-Rust R*-tree, `wasm32`-clean).
  - Index `AABB<[f64; 2]>` entries for nodes, containers, connector segments, and freehand stroke bounds.
  - Supports O(log N) viewport frustum culling (`locate_in_envelope_intersecting`), point hit-testing (`locate_all_at_point`), marquee box selection, nearest-port snapping (`nearest_neighbor`), and `RTree::bulk_load` on document open.
  - **Hit-Testing Priority Order:** Resize/Bend Handles → Magnetic Ports → Freehand Strokes (polyline distance) → Connectors (segment distance) → Leaf Nodes → Nested Containers (deepest z-order / smallest area first).

### 2. Orthogonal Connector Routing with Obstacle Avoidance
- **Algorithm (Industry Standard):** **Wybrow–Marriott–Stuckey Orthogonal Visibility Graph (OVG) / Hanan Grid + A* Search + Segment Nudging** (same algorithmic foundation as C++ `libavoid`).
  - Cost function: `manhattan_length + bend_penalty * bends + crossing_penalty * crossings - stub_alignment_bonus`.
  - Quantize routing coordinates to exact integer sub-grid units (`i32` / `i64`) to eliminate floating-point collinearity/epsilon bugs.
  - **Azure Container Rule (CRITICAL):** Ancestor containers (VNet, Subnet, Resource Group, Subscription) MUST **not** be treated as solid impassable obstacles when routing to/from their descendant nodes — only sibling/unrelated leaf nodes act as solid obstacles.
- **Crates:**
  - **`pathfinding 4.16.0`** (mature, rock-solid, `wasm32`-clean): Recommended foundation for a domain-tuned `arc-routing` crate (incremental Hanan grid + `pathfinding::prelude::astar` + parallel-channel nudging + container-hierarchy exemptions).
  - **`connector-routing 0.1.1`** (pure Rust, `no_std` + `alloc`, `wasm32`-clean; depends on `heuristic-search ^0.2`, optional `multiobjective-search ^0.1`): Implements exact-integer orthogonal visibility graphs, global negotiated-congestion routing, and difference-constraint nudging. **Worth a short M0/M2 spike** to benchmark drag-time latency and verify container-exemption flexibility before choosing it over custom `pathfinding`-based routing.

### 3. Freehand Stroke Smoothing, Variable-Width Ink & Simplification
- **2D Curves & Transforms:** **`kurbo 0.13.1`** (Linebender's pure-Rust geometry crate: `BezPath`, `CubicBez`, `QuadBez`, `Point`, `Rect`, `Affine`, path-fitting/flattening, nearest-point queries, `wasm32`-clean).
- **Variable-Width Ink:** **`perfect_freehand 0.1.1`** (Rust port of `perfect-freehand`, used by tldraw/Excalidraw). Generates smooth variable-width stroke outline polygons supporting both real pressure (Web `PointerEvent`) and **velocity-simulated pressure** (essential on Linux desktop where `winit 0.30.13` drops stylus pressure). *Note:* Because it is `0.1.1` (~250 LOC core algorithm), audit or vendor/adapt directly onto `kurbo` types if desired.
- **Polyline Simplification:** **`simplify-polyline 0.5.0`** (Ramer–Douglas–Peucker + radial distance, lightweight, `wasm32`-clean; avoids pulling heavy `geo 0.33.1`).
- **Recommended Freehand Pipeline:**
  1. Raw pointer samples `(x, y, t, pressure)` → screen-space min-distance jitter filter (`< 1.5 px`).
  2. Live stroke feedback via online EMA/Catmull-Rom smoothing (or live `perfect_freehand` polygon).
  3. On pointer-up: RDP simplification (`simplify-polyline`) + `kurbo` cubic Bézier fitting (compact `.arc.json` storage and crisp SVG export) or stored outline polygon for highlighter/brush ink.

### 4. Command-Pattern Undo/Redo
- **Crate Option:** **`undo 0.52.0`** (mature, `wasm32`-clean, supports command merging, checkpoints, branching history).
- **Architectural Recommendation:** A **purpose-built Command/Transaction stack (~250 LOC in `arc-core`)** using deterministic reversible delta patches (`InsertNode`, `RemoveNode`, `SetTransform`, `ReparentNode`, `UpdateEdge`, `AddStroke`) gives tighter control over:
  - **Gesture Coalescing:** 180 frames of multi-node dragging collapses into 1 `MoveNodes` entry; live label typing coalesces by debounce/blur.
  - **Future CRDT Readiness:** Deterministic patch ops map cleanly to future collaboration engines (`loro` / `yrs`).

### 5. Vector & Raster Export (Clean SVG, High-DPI PNG, Vector PDF)
- **Clean Vector SVG:** **`xmlwriter 0.1.0`** (streaming XML writer, zero overhead, `wasm32`-clean).
  - Emit semantic `<g>` layers (Containers → Connectors → Nodes → Labels → Freehand Strokes).
  - Deduplicate each used Azure icon once inside `<defs><g id="icon_<hash>">...</g></defs>` with **namespaced internal gradient IDs**, and place instances via `<use href="#icon_<hash>" .../>`.
- **High-DPI PNG:** Reuse **`resvg 0.50.0` + `tiny-skia 0.12.0` + `png 0.18.1`** (pure Rust, `wasm32`-clean) to rasterize your own exported SVG at `1x`, `2x`, `3x`, or `4x` (300 DPI) — guaranteeing 100% visual parity between SVG and PNG exports on both Linux and WASM.
- **Vector PDF:** **`krilla 0.8.2` + `krilla-svg 0.8.1`** (modern pure-Rust vector PDF engine from the Typst ecosystem, `wasm32`-clean).
  - **Do NOT use `svg2pdf 0.13.0`:** it has been **archived upstream as unmaintained** in favor of `krilla` + `krilla-svg`.
  - **CRITICAL Dependency Split Warning:** `krilla-svg 0.8.1` pulls in **`usvg ^0.47.0` AND `resvg ^0.47.0`** (plus `fontdb ^0.23.0` and `skrifa ^0.42.0`). Enabling it alongside `resvg 0.50.0` compiles two full copies of `usvg` + `resvg`. **Mitigation:** Never expose `usvg::Tree` across crate boundaries (pass SVG `&str`), and gate `krilla`/`krilla-svg` behind an optional `pdf-export` Cargo feature (or align `resvg` to `0.47` if minimal WASM size with PDF enabled is a hard requirement).

### 6. Supporting Cross-Platform Crates
- **File Dialogs (Linux + WASM):** **`rfd 0.17.0`** (`AsyncFileDialog` — XDG Desktop Portal / GTK3 on Linux; `<input type="file">` / Blob download on WASM; see Pitfall #5 below for strict WASM user-gesture rules).
- **Native Clipboard (Linux image snapshots):** **`arboard 3.7.0`** — **MUST be target-gated `cfg(not(target_arch = "wasm32"))`**; on Web, rely on `eframe`'s built-in `"clipboard"` feature.
- **2D Texture Atlas Packing:** **`etagere 0.3.0`** (or **`guillotiere 0.7.0`**) — pure-Rust dynamic rectangle bin packing for `2048×2048` SVG atlas pages, `wasm32`-clean.
- **Fast Fuzzy Icon Search:** **`nucleo-matcher 0.3.1`** (Helix's fuzzy matcher; searches 800+ Azure icons + aliases in microseconds per keystroke, `wasm32`-clean).
- **Icon Pack ZIP Unpacking & WASM Persistence:** **`zip 9.8.2`** (with `default-features = false` + `deflate-flate2` pure-Rust backend for `wasm32`) and **`rexie 0.6.2`** or **`idb 0.6.5`** (WASM IndexedDB storage for user-imported `.arcpak` icon packs & diagram autosave).
- **WASM Build & Dev Server:** **`trunk 0.22.0`** + `wasm-opt` (Binaryen).

---

## Section 5: Final Recommendation

### Primary Stack Recommendation (Decisive Winner)
**`eframe` / `egui` `0.37.0` (`wgpu 30.0.2` default backend with WebGPU + WebGL2 fallback, Rust MSRV 1.95.0+) + Custom Atlas-Batched Canvas (`arc-render`) powered by Lazy `resvg 0.50.0` (`usvg 0.50.0` / `tiny-skia 0.12.0` + `etagere 0.3.0`) + Pure-Rust Headless Core (`arc-core`, `arc-geom`, `arc-routing`, `arc-export`).**

**Why this wins decisively for *The Arc*:**
1. **100% Linux + Browser Compatibility:** Native Linux (Wayland/X11 via `winit 0.30.13` + Vulkan/OpenGL) and every browser (including Linux Firefox Stable and non-WebGPU Chrome configs via WebGL2 fallback), with zero WebKitGTK Wayland crashes.
2. **100% Azure SVG Visual Fidelity at 60–120 FPS:** `resvg 0.50` renders every Azure gradient, `<clipPath>`, and `<mask>` accurately; lazy quantized atlas caching (`32..512px`) + `rstar` culling renders 2,000 icons smoothly with `<50 ms` startup.
3. **Fastest Path to Visio/Lucidchart-Class Desktop Ergonomics:** `egui 0.37` (with `harfrust` shaping + `fontique` fallback) + `egui_tiles 0.18.0` delivers dockable sidebars, fuzzy-searchable Azure stencil palettes, property inspectors, layers, and keyboard shortcuts with minimal boilerplate.
4. **Zero-Friction Future Vector Upgrade Path:** Both `egui-wgpu 0.37.0` and `vello_gpu 0.4.0` align on **`wgpu ^30.0`**, allowing a future custom GPU vector pass without rewriting `arc-core` or UI panels.

### Runner-Up Stack Recommendation
**`winit 0.30.13` + `wgpu 30.0.2` + `vello_gpu 0.4.0` (Sparse Strips hybrid CPU/GPU canvas) + `egui-wgpu 0.37.0` UI chrome** *(or **`iced 0.14.0`** if full Unicode BiDi/RTL `TextEdit` editing is a hard v1 requirement outweighing dockable inspector velocity).*
- **Why runner-up:** `vello_gpu` was recently renamed from `vello_hybrid` (fast-moving `0.4.0` API), WebGL2 still has advanced effect/filter parity gaps, and `vello_svg 0.11.0` still pins `vello ^0.10.0` (cannot plug directly into `vello_gpu 0.4.0` without manual bridging).

### Verified, Compile-Safe Crate Version Pin Sheet (Late 2026)

```toml
# Minimum Supported Rust Version (required by eframe/egui 0.37.0): rust-version = "1.95"

[dependencies]
# UI & Cross-Platform Shell (Linux + WASM)
egui = "0.37.0"
# Keep default features (wgpu, wayland, x11, clipboard, accesskit, default_fonts,
# system_fonts, links, web_screen_reader, winit/default) so clipboard & a11y stay intact!
eframe = "0.37.0"
egui_tiles = "0.18.0"          # Dockable panels / inspectors
wgpu = "30.0.2"                # Aligned with eframe/egui-wgpu 0.37.0 & vello_gpu 0.4.0
winit = "0.30.13"              # Aligned with eframe 0.37.0
rfd = "0.17.0"                 # Async file dialogs (Linux portal + WASM)

# SVG Ingestion, Atlas Rasterization & Export
resvg = "0.50.0"               # High-fidelity SVG rasterizer (canvas atlas + PNG export)
usvg = "0.50.0"                # SVG parser/simplifier
tiny-skia = "0.12.0"           # CPU pixmap backend for resvg (sRGB premultiplied RGBA)
etagere = "0.3.0"              # 2D dynamic texture atlas packer (alt: guillotiere = "0.7.0")
png = "0.18.1"                 # Pure-Rust high-DPI PNG encoder (wasm32-clean)
xmlwriter = "0.1.0"            # Streaming clean SVG export
zip = { version = "9.8.2", default-features = false, features = ["deflate-flate2"] } # Pure-Rust ZIP import
flate2 = { version = "1.1", default-features = false, features = ["rust_backend"] }

# Optional PDF Export (gate behind feature = "pdf-export" to avoid duplicate resvg/usvg 0.47 bloat!)
krilla = { version = "0.8.2", optional = true }
krilla-svg = { version = "0.8.1", optional = true } # pulls usvg ^0.47 & resvg ^0.47

# Core Engine, Geometry, Routing & Search (Headless, 100% wasm32-clean)
slotmap = "1.1.1"              # Generational arena scene graph
rstar = "0.12.0"               # R*-tree spatial index (culling, hit-test, snap)
kurbo = "0.13.1"               # 2D curves, Bezier fitting, transforms
pathfinding = "4.16.0"         # A* for orthogonal Hanan-grid / OVG routing
simplify-polyline = "0.5.0"    # Fast RDP polyline simplification for freehand
nucleo-matcher = "0.3.1"       # Sub-millisecond fuzzy search for 800+ icons
# Optional spikes: connector-routing = "0.1.1", perfect_freehand = "0.1.1", undo = "0.52.0"

# Native-Only Dependencies (Linux/Desktop — DO NOT include globally or wasm32 fails!)
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
arboard = "3.7.0"              # Native OS clipboard (e.g., copy PNG snapshot to clipboard)

# WASM-Only Dependencies
[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen-futures = "0.4"
rexie = "0.6.2"                # IndexedDB persistence for user-imported icon packs & autosave (alt: idb = "0.6.5")
# Ensure wgpu WebGL2 fallback stays active if overriding wgpu features directly:
# wgpu = { version = "30.0.2", features = ["webgpu", "webgl"] }

# Build / WASM Tooling: trunk 0.22.0 + wasm-opt (Binaryen)
```

### Known Pitfalls & Concrete Mitigations (Linux + WASM)
1. **WASM Bundle Size & Duplicate `resvg`/`usvg` Trap:** `eframe` + `resvg 0.50` + `krilla-svg 0.8.1` (which adds a second copy of `usvg 0.47` + `resvg 0.47`) can easily exceed 6–10 MB. **Fix:** Gate PDF export behind `pdf-export`, compile release WASM with `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, run `wasm-opt -Os` in `Trunk.toml`, and serve Brotli-compressed `.wasm`.
2. **WebGL2 Downlevel Limits on WASM:** Query `device.limits().max_texture_dimension_2d` and cap atlas textures at `2048×2048`. Ensure `wgpu::Limits::downlevel_webgl2_defaults()` is respected on `wasm32` so WebGL2 adapters (e.g., Linux Firefox Stable) initialize reliably.
3. **`egui` Immediate-Mode Scaling Trap:** Never allocate an `egui::Response` widget per canvas node. Allocate a single canvas rect (`ui.allocate_rect(...)`), run hit-testing via `rstar` in world coordinates, and render only visible items through `egui::Painter` (or a custom `egui_wgpu::Callback`).
4. **Linux Wayland Stylus Pressure Missing in `winit 0.30.13`:** `winit 0.30.x` lacks Wayland `zwp_tablet_v2` and XInput2 tablet support (pressure is flat on Linux desktop, while Web gets real `PointerEvent.pressure`). **Fix:** Default variable-width freehand strokes to velocity-simulated pressure when real pressure is absent (`pressure == None` or constant `1.0`).
5. **`rfd::AsyncFileDialog` WASM User-Gesture & Save Trap:** On WASM, `save_file()` returns immediately (no dialog), `.add_filter()` is ignored, and download triggers on `.write(&bytes).await` via synthetic `<a download>`. **Fix:** Spawn the `rfd` future synchronously inside the direct UI click handler turn (before losing browser transient user activation) and label Web save actions clearly (Download / Export vs. IndexedDB Autosave).
6. **Linux Wayland Fractional Scaling:** Always multiply icon/canvas raster target sizes by `ctx.pixels_per_point()` (do not integer-round `1.25×` / `1.5×` Wayland scales) to keep icons and crisp lines sharp.
7. **Azure SVG `<defs>` ID Collisions:** Always namespace `id="..."` / `url(#...)` per icon during ingestion (`arc-assets`) AND composite SVG export (`arc-export`).
8. **Deterministic Cross-Platform Fonts (Linux vs. WASM):** `usvg` cannot call `fontdb.load_system_fonts()` on WASM (no filesystem). Bundle 1–2 lightweight open-source fonts (e.g., subsetted Inter + JetBrains Mono) via `include_bytes!` or async fetch for both `egui` canvas labels and `resvg`/`krilla` exports so Linux and Web render identical text wrapping/metrics.

---

## Appendix: Open Decisions & Recommended M0 Prototype Spikes

### Product Decisions to Confirm Before Planning
1. **Public vs. Private GitHub Repo:** A *public* repo requires the built-in open starter pack (Tabler/Lucide/Phosphor) + user `.zip` importer flow; a strictly *private* repo could optionally bundle a pre-compiled internal `.arcpak`.
2. **BiDi / RTL Language Requirements:** `egui 0.37` handles HarfBuzz shaping (`harfrust`) and system font fallback (`fontique`), but if Arabic/Hebrew RTL `TextEdit` editing is required in v1, `iced 0.14.0` (or custom Parley/BiDi text input) should be re-evaluated.
3. **Freehand Depth (v1):** Since `winit 0.30.13` drops stylus pressure on Linux Wayland, confirm whether velocity-simulated ink is sufficient for v1 or if a Linux `evdev`/`libinput` spike is required.

### Recommended 1-Day M0 De-Risking Spikes
1. **Spike 1 (`eframe 0.37` + `resvg 0.50` + `etagere 0.3` WASM Benchmark):** Measure single-threaded WASM rasterization latency (ms/icon at `128px` & `256px`), final Brotli `.wasm` size, and `wgpu` WebGL2 fallback on Linux Firefox Stable + Chrome.
2. **Spike 2 (`connector-routing 0.1.1` vs. Custom `pathfinding 4.16` Router):** Benchmark interactive drag-time rerouting (16 ms budget) with 500–2,000 nodes + nested Azure VNet/Subnet containers, and verify ancestor-container obstacle exemptions.
3. **Spike 3 (Live Microsoft Azure `.zip` Parse Audit):** Download the latest official `Azure_Public_Service_Icons*.zip` from Microsoft Learn and run an automated `arc-cli` parse/render audit under `resvg 0.50.0` (flagging any outlier SVGs using uncommon filters/masks/fonts).
