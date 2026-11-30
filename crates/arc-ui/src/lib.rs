//! `arc-ui` — Shared cross-platform (`Linux` + `WASM`) `eframe::App` shell for The Arc.

use std::collections::HashSet;

use arc_assets::IconCatalog;
use arc_core::{
    BoundaryKind, CanvasBackground, ColorRgba, Connector, Document, FreehandStroke, FreehandTool,
    HistoryStack, IconRef, LayerKind, Node, NodeId, Page, PatchOp, Point64, Rect64, StrokeId,
    StrokeSample, Transaction, build_delete_nodes_tx,
};
use arc_geom::{
    Camera, GuideLine, HitTarget, ResizeHandle, SpatialIndex, apply_resize, build_stroke_outline,
    filter_jitter, hit_test_resize_handle, snap_bounds,
};
use arc_render::{IconTextureCache, RenderOverlay, RenderTarget, draw_page};
use arc_routing::route_all_connectors;
use egui::{Color32, CursorIcon, Key, Modifiers, PointerButton, Sense, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Select,
    Connect,
    Pen,
    Highlighter,
    FreehandArrow,
    Eraser,
}

struct DragState {
    anchor_node: NodeId,
    start_world: Point64,
    initial_bounds: Vec<(NodeId, Rect64)>,
}

struct ResizeState {
    node_id: NodeId,
    handle: ResizeHandle,
    initial_bounds: Rect64,
}

pub struct ArcApp {
    pub doc: Document,
    pub active_page_idx: usize,
    pub history: HistoryStack,
    pub catalog: IconCatalog,
    pub camera: Camera,
    pub tool: ActiveTool,
    pub selected_nodes: HashSet<NodeId>,
    pub selected_strokes: HashSet<StrokeId>,
    pub active_guides: Vec<GuideLine>,
    pub drop_target_boundary: Option<NodeId>,
    pub connect_source: Option<NodeId>,
    pub search_query: String,
    pub status_message: String,
    pub dark_ui: bool,
    pub canvas_bg: CanvasBackground,
    pub ink_color: ColorRgba,
    pub ink_width: f32,
    drag_state: Option<DragState>,
    resize_state: Option<ResizeState>,
    hovered_resize_handle: Option<ResizeHandle>,
    live_stroke_samples: Vec<StrokeSample>,
    live_stroke_outline: Vec<Point64>,
    texture_cache: IconTextureCache,
}

impl Default for ArcApp {
    fn default() -> Self {
        let mut doc = Document::new("Azure Hub-Spoke Starter");
        let layer = doc.pages[0].default_layer_id(LayerKind::Architecture);

        let vnet = Node::new_boundary(
            layer,
            BoundaryKind::VirtualNetwork,
            "vnet-hub-eastus",
            Rect64::new(64.0, 64.0, 520.0, 320.0),
        );
        let vnet_id = vnet.id;
        doc.pages[0].nodes.insert(vnet_id, vnet);

        let mut gw = Node::new_icon(
            layer,
            "App Gateway",
            IconRef::new("starter", "router"),
            Rect64::new(112.0, 176.0, 64.0, 64.0),
        );
        gw.parent = Some(vnet_id);
        let gw_id = gw.id;
        doc.pages[0].nodes.insert(gw_id, gw);

        let mut aks = Node::new_icon(
            layer,
            "AKS Cluster",
            IconRef::new("starter", "container"),
            Rect64::new(288.0, 176.0, 64.0, 64.0),
        );
        aks.parent = Some(vnet_id);
        let aks_id = aks.id;
        doc.pages[0].nodes.insert(aks_id, aks);

        let mut sql = Node::new_icon(
            layer,
            "Azure SQL",
            IconRef::new("starter", "database"),
            Rect64::new(464.0, 176.0, 64.0, 64.0),
        );
        sql.parent = Some(vnet_id);
        let sql_id = sql.id;
        doc.pages[0].nodes.insert(sql_id, sql);

        let c1 = Connector::new(layer, gw_id, aks_id);
        let c2 = Connector::new(layer, aks_id, sql_id);
        doc.pages[0].connectors.insert(c1.id, c1);
        doc.pages[0].connectors.insert(c2.id, c2);
        route_all_connectors(&mut doc.pages[0]);

        Self {
            doc,
            active_page_idx: 0,
            history: HistoryStack::new(256),
            catalog: IconCatalog::with_starter_pack(),
            camera: Camera::default(),
            tool: ActiveTool::Select,
            selected_nodes: HashSet::new(),
            selected_strokes: HashSet::new(),
            active_guides: Vec::new(),
            drop_target_boundary: None,
            connect_source: None,
            search_query: String::new(),
            status_message: "Ready — drag an official Azure Icons .zip onto the window to import."
                .to_string(),
            dark_ui: true,
            canvas_bg: CanvasBackground::Light,
            ink_color: ColorRgba::new(239, 68, 68, 230),
            ink_width: 5.0,
            drag_state: None,
            resize_state: None,
            hovered_resize_handle: None,
            live_stroke_samples: Vec::new(),
            live_stroke_outline: Vec::new(),
            texture_cache: IconTextureCache::default(),
        }
    }
}

impl ArcApp {
    fn active_page(&self) -> &Page {
        &self.doc.pages[self
            .active_page_idx
            .min(self.doc.pages.len().saturating_sub(1))]
    }

    fn active_page_mut(&mut self) -> &mut Page {
        let idx = self
            .active_page_idx
            .min(self.doc.pages.len().saturating_sub(1));
        &mut self.doc.pages[idx]
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            let name = file
                .path()
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("pack.zip")
                .to_string();

            #[cfg(not(target_arch = "wasm32"))]
            if name.to_ascii_lowercase().ends_with(".zip") {
                match file.bytes() {
                    Ok(bytes) => {
                        let pack_id = if name.to_ascii_lowercase().contains("azure") {
                            "azure-public"
                        } else {
                            "custom-zip"
                        };
                        match self.catalog.import_zip_bytes(pack_id, &name, &bytes) {
                            Ok(count) => {
                                self.status_message =
                                    format!("Imported {count} normalized SVG icons from {name}!");
                            }
                            Err(e) => {
                                self.status_message = format!("Pack import failed: {e}");
                            }
                        }
                    }
                    Err(e) => {
                        self.status_message = format!("Could not read dropped file {name}: {e}");
                    }
                }
            }

            #[cfg(target_arch = "wasm32")]
            if name.to_ascii_lowercase().ends_with(".zip") {
                self.status_message = format!(
                    "Dropped {name} — async WASM pack ingestion connects in M1 IndexedDB store."
                );
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(Key::Z) {
                if i.modifiers.shift {
                    let _ = self.history.redo(&mut self.doc);
                } else {
                    let _ = self.history.undo(&mut self.doc);
                }
                route_all_connectors(self.active_page_mut());
            }
            if i.modifiers.command && i.key_pressed(Key::Y) {
                let _ = self.history.redo(&mut self.doc);
                route_all_connectors(self.active_page_mut());
            }
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                let page_id = self.active_page().id;
                let ids: Vec<_> = self.selected_nodes.iter().copied().collect();
                if let Some(tx) = build_delete_nodes_tx(&self.doc, page_id, &ids) {
                    let _ = self.history.execute(&mut self.doc, tx);
                    self.selected_nodes.clear();
                }
            }
        });
    }
}

impl eframe::App for ArcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.dark_ui {
            ctx.set_visuals(egui::Visuals::dark());
        } else {
            ctx.set_visuals(egui::Visuals::light());
        }

        self.texture_cache.begin_frame();
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        // Top Toolbar
        egui::Panel::top("arc_toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("The Arc");
                ui.separator();
                for (tool, label) in [
                    (ActiveTool::Select, "Select"),
                    (ActiveTool::Connect, "Connect"),
                    (ActiveTool::Pen, "Pen"),
                    (ActiveTool::Highlighter, "Highlighter"),
                    (ActiveTool::FreehandArrow, "Arrow"),
                    (ActiveTool::Eraser, "Eraser"),
                ] {
                    if ui.selectable_label(self.tool == tool, label).clicked() {
                        self.tool = tool;
                        self.connect_source = None;
                    }
                }
                ui.separator();

                ui.menu_button("+ Boundary", |ui| {
                    for kind in [
                        BoundaryKind::Subscription,
                        BoundaryKind::ResourceGroup,
                        BoundaryKind::VirtualNetwork,
                        BoundaryKind::Subnet,
                        BoundaryKind::AvailabilityZone,
                        BoundaryKind::OnPremises,
                    ] {
                        if ui.button(kind.display_label()).clicked() {
                            let page_id = self.active_page().id;
                            let layer =
                                self.active_page().default_layer_id(LayerKind::Architecture);
                            let node = Node::new_boundary(
                                layer,
                                kind,
                                kind.display_label(),
                                Rect64::new(
                                    self.camera.pan.x + 120.0,
                                    self.camera.pan.y + 120.0,
                                    320.0,
                                    220.0,
                                ),
                            );
                            let _ = self.history.execute(
                                &mut self.doc,
                                Transaction::new(
                                    "Add boundary",
                                    vec![PatchOp::InsertNode { page_id, node }],
                                ),
                            );
                            ui.close();
                        }
                    }
                });

                let page = self.active_page_mut();
                ui.checkbox(&mut page.grid.snap_enabled, "Snap");
                ui.checkbox(&mut page.grid.visible, "Grid");

                if ui.button("Auto-Route").clicked() {
                    route_all_connectors(self.active_page_mut());
                }
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    let _ = self.history.undo(&mut self.doc);
                    route_all_connectors(self.active_page_mut());
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    let _ = self.history.redo(&mut self.doc);
                    route_all_connectors(self.active_page_mut());
                }

                ui.separator();
                let bg_label = match self.canvas_bg {
                    CanvasBackground::Light => "Canvas: Light",
                    CanvasBackground::Dark => "Canvas: Dark",
                    CanvasBackground::Transparent => "Canvas: Grid",
                };
                if ui.button(bg_label).clicked() {
                    self.canvas_bg = match self.canvas_bg {
                        CanvasBackground::Light => CanvasBackground::Dark,
                        CanvasBackground::Dark => CanvasBackground::Light,
                        CanvasBackground::Transparent => CanvasBackground::Light,
                    };
                }
                if ui
                    .button(if self.dark_ui {
                        "UI: Dark"
                    } else {
                        "UI: Light"
                    })
                    .clicked()
                {
                    self.dark_ui = !self.dark_ui;
                }
            });
        });

        // Bottom Multi-Page Tabs + Status Bar
        egui::Panel::bottom("arc_status").show(ui, |ui| {
            ui.horizontal(|ui| {
                for idx in 0..self.doc.pages.len() {
                    let name = self.doc.pages[idx].name.clone();
                    if ui
                        .selectable_label(self.active_page_idx == idx, name)
                        .clicked()
                    {
                        self.active_page_idx = idx;
                        self.selected_nodes.clear();
                    }
                }
                if ui.button("+ Page").clicked() {
                    let n = self.doc.pages.len() + 1;
                    self.doc.pages.push(Page::new(format!("Page {n}")));
                    self.active_page_idx = self.doc.pages.len() - 1;
                }
                ui.separator();
                ui.label(format!("Zoom: {:.0}%", self.camera.zoom * 100.0));
                ui.separator();
                ui.label(&self.status_message);
            });
        });

        // Left Stencil Palette (Fuzzy Search)
        egui::Panel::left("arc_palette")
            .default_size(230.0)
            .show(ui, |ui| {
                ui.heading("Stencils");
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("Fuzzy search (aks, vnet, sql...)"),
                );
                ui.small("Tip: Drop Microsoft's Azure Icons .zip onto the window.");
                ui.separator();

                let matches: Vec<_> = self
                    .catalog
                    .search(&self.search_query, 80)
                    .into_iter()
                    .map(|e| (e.icon_ref(), e.display_name.clone(), e.category.clone()))
                    .collect();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (iref, display, cat) in matches {
                        let btn = egui::Button::new(format!("{display}\n[{cat}]"))
                            .min_size(Vec2::new(ui.available_width(), 34.0));
                        if ui.add(btn).clicked() {
                            let page_id = self.active_page().id;
                            let layer =
                                self.active_page().default_layer_id(LayerKind::Architecture);
                            let node = Node::new_icon(
                                layer,
                                display,
                                iref,
                                Rect64::new(
                                    self.camera.pan.x + 160.0,
                                    self.camera.pan.y + 160.0,
                                    64.0,
                                    64.0,
                                ),
                            );
                            let _ = self.history.execute(
                                &mut self.doc,
                                Transaction::new(
                                    "Insert icon",
                                    vec![PatchOp::InsertNode { page_id, node }],
                                ),
                            );
                        }
                    }
                });
            });

        // Right Inspector & Layers Panel
        egui::Panel::right("arc_inspector")
            .default_size(240.0)
            .show(ui, |ui| {
                ui.heading("Inspector");
                if let Some(&sel_id) = self.selected_nodes.iter().next() {
                    let mut size_changed = false;
                    if let Some(node) = self.active_page_mut().nodes.get_mut(&sel_id) {
                        ui.label("Label:");
                        ui.text_edit_singleline(&mut node.label);
                        ui.checkbox(&mut node.position_locked, "Lock Position (IaC Diff)");
                        ui.label(format!("Pos: ({:.0}, {:.0})", node.bounds.x, node.bounds.y));
                        let (min_w, min_h) = min_node_size(node.kind.is_boundary());
                        ui.horizontal(|ui| {
                            ui.label("W:");
                            let rw = ui.add(
                                egui::DragValue::new(&mut node.bounds.width)
                                    .speed(2.0)
                                    .range(min_w..=10_000.0)
                                    .max_decimals(0),
                            );
                            ui.label("H:");
                            let rh = ui.add(
                                egui::DragValue::new(&mut node.bounds.height)
                                    .speed(2.0)
                                    .range(min_h..=10_000.0)
                                    .max_decimals(0),
                            );
                            if rw.changed() || rh.changed() {
                                node.position_locked = true;
                                size_changed = true;
                            }
                        });
                    }
                    if size_changed {
                        route_all_connectors(self.active_page_mut());
                    }
                } else {
                    ui.weak("Select a node or boundary to inspect properties.");
                }

                ui.separator();
                ui.heading("Layers");
                for layer in &mut self.active_page_mut().layers {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut layer.visible, &layer.name);
                    });
                }

                if matches!(
                    self.tool,
                    ActiveTool::Pen | ActiveTool::Highlighter | ActiveTool::FreehandArrow
                ) {
                    ui.separator();
                    ui.heading("Freehand Ink");
                    ui.add(egui::Slider::new(&mut self.ink_width, 2.0..=24.0).text("Width"));
                }
            });

        // Center Infinite Canvas (Single Allocated Rect)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                let origin = Point64::new(f64::from(rect.min.x), f64::from(rect.min.y));

                // Wheel zoom around cursor
                let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                if response.hovered() && scroll_y.abs() > 0.01 {
                    let factor = (1.0 + f64::from(scroll_y) * 0.0015).clamp(0.8, 1.25);
                    if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                        self.camera.zoom_around(
                            factor,
                            Point64::new(f64::from(pos.x), f64::from(pos.y)),
                            origin,
                        );
                    }
                }

                // Middle-mouse or Space+drag pan
                let space_held = ctx.input(|i| i.key_down(Key::Space));
                if response.dragged_by(PointerButton::Middle)
                    || (space_held && response.dragged_by(PointerButton::Primary))
                {
                    let d = response.drag_delta();
                    self.camera
                        .pan_by_screen_delta(f64::from(d.x), f64::from(d.y));
                }

                let spatial = SpatialIndex::build(self.active_page());
                let alt_bypass = ctx.input(|i| i.modifiers.contains(Modifiers::ALT));
                let shift_held = ctx.input(|i| i.modifiers.contains(Modifiers::SHIFT));
                let world_cursor = response.interact_pointer_pos().map(|p| {
                    self.camera
                        .screen_to_world(Point64::new(f64::from(p.x), f64::from(p.y)), origin)
                });
                let hover_world = ctx.input(|i| i.pointer.hover_pos()).map(|p| {
                    self.camera
                        .screen_to_world(Point64::new(f64::from(p.x), f64::from(p.y)), origin)
                });
                let handle_tolerance = 9.0 / self.camera.zoom;

                // Update resize handle hover & OS cursor feedback in Select mode.
                self.hovered_resize_handle = None;
                if self.tool == ActiveTool::Select && !space_held {
                    if let Some(rs) = &self.resize_state {
                        self.hovered_resize_handle = Some(rs.handle);
                        ctx.set_cursor_icon(resize_cursor_icon(rs.handle));
                    } else if response.hovered()
                        && let Some(hw) = hover_world
                        && self.selected_nodes.len() == 1
                        && let Some(&sel_id) = self.selected_nodes.iter().next()
                        && let Some(node) = self.active_page().nodes.get(&sel_id)
                        && let Some(handle) =
                            hit_test_resize_handle(node.bounds, hw, handle_tolerance)
                    {
                        self.hovered_resize_handle = Some(handle);
                        ctx.set_cursor_icon(resize_cursor_icon(handle));
                    }
                }

                // Tool Interactions
                if !space_held {
                    match self.tool {
                        ActiveTool::Select => {
                            if response.drag_started_by(PointerButton::Primary)
                                && let Some(wpt) = world_cursor
                            {
                                // Priority 1: Resize handles on the currently selected node/boundary.
                                let started_resize = if self.selected_nodes.len() == 1
                                    && let Some(&sel_id) = self.selected_nodes.iter().next()
                                    && let Some(node) = self.active_page().nodes.get(&sel_id)
                                    && let Some(handle) =
                                        hit_test_resize_handle(node.bounds, wpt, handle_tolerance)
                                {
                                    self.resize_state = Some(ResizeState {
                                        node_id: sel_id,
                                        handle,
                                        initial_bounds: node.bounds,
                                    });
                                    true
                                } else {
                                    false
                                };

                                if !started_resize {
                                    match spatial.hit_test(
                                        self.active_page(),
                                        wpt,
                                        8.0 / self.camera.zoom,
                                    ) {
                                        Some(HitTarget::Node(nid)) => {
                                            if !self.selected_nodes.contains(&nid) {
                                                self.selected_nodes.clear();
                                                self.selected_nodes.insert(nid);
                                            }
                                            let mut moving: Vec<NodeId> =
                                                self.selected_nodes.iter().copied().collect();
                                            let mut extras = Vec::new();
                                            for &id in &moving {
                                                extras
                                                    .extend(self.active_page().descendant_ids(id));
                                            }
                                            for e in extras {
                                                if !moving.contains(&e) {
                                                    moving.push(e);
                                                }
                                            }
                                            let initial_bounds = moving
                                                .into_iter()
                                                .filter_map(|id| {
                                                    self.active_page()
                                                        .nodes
                                                        .get(&id)
                                                        .map(|n| (id, n.bounds))
                                                })
                                                .collect();
                                            self.drag_state = Some(DragState {
                                                anchor_node: nid,
                                                start_world: wpt,
                                                initial_bounds,
                                            });
                                        }
                                        _ => {
                                            self.selected_nodes.clear();
                                        }
                                    }
                                }
                            } else if response.dragged_by(PointerButton::Primary)
                                && let (Some(wpt), Some(rs)) = (world_cursor, &self.resize_state)
                            {
                                let (node_id, handle, initial_bounds) =
                                    (rs.node_id, rs.handle, rs.initial_bounds);
                                let grid = self.active_page().grid;
                                let page = self.active_page_mut();
                                if let Some(node) = page.nodes.get_mut(&node_id) {
                                    let min_size = min_node_size(node.kind.is_boundary());
                                    node.bounds = apply_resize(
                                        initial_bounds,
                                        handle,
                                        wpt,
                                        min_size,
                                        grid,
                                        alt_bypass,
                                        shift_held,
                                    );
                                }
                                route_all_connectors(page);
                            } else if response.dragged_by(PointerButton::Primary)
                                && let (Some(wpt), Some(drag)) = (world_cursor, &self.drag_state)
                            {
                                let raw_dx = wpt.x - drag.start_world.x;
                                let raw_dy = wpt.y - drag.start_world.y;
                                if let Some((_, anchor_init)) = drag
                                    .initial_bounds
                                    .iter()
                                    .find(|(id, _)| *id == drag.anchor_node)
                                {
                                    let moving_ids: Vec<NodeId> =
                                        drag.initial_bounds.iter().map(|(id, _)| *id).collect();
                                    let cand = anchor_init.translate(raw_dx, raw_dy);
                                    let snapped = snap_bounds(
                                        cand,
                                        self.active_page(),
                                        &moving_ids,
                                        6.0 / self.camera.zoom,
                                        alt_bypass,
                                    );
                                    let dx = snapped.bounds.x - anchor_init.x;
                                    let dy = snapped.bounds.y - anchor_init.y;
                                    self.active_guides = snapped.guides;
                                    self.drop_target_boundary = spatial.deepest_boundary_at(
                                        self.active_page(),
                                        snapped.bounds.center(),
                                        drag.anchor_node,
                                    );
                                    let initial = drag.initial_bounds.clone();
                                    let page = self.active_page_mut();
                                    for (id, orig) in initial {
                                        if let Some(n) = page.nodes.get_mut(&id) {
                                            n.bounds = orig.translate(dx, dy);
                                        }
                                    }
                                    route_all_connectors(page);
                                }
                            } else if response.drag_stopped() {
                                if let Some(rs) = self.resize_state.take() {
                                    let page_id = self.active_page().id;
                                    if let Some(n) =
                                        self.active_page_mut().nodes.get_mut(&rs.node_id)
                                        && n.bounds != rs.initial_bounds
                                    {
                                        n.position_locked = true;
                                        let new_bounds = n.bounds;
                                        self.history.push_applied(Transaction::new(
                                            "Resize node",
                                            vec![PatchOp::SetNodeBounds {
                                                page_id,
                                                node_id: rs.node_id,
                                                old_bounds: rs.initial_bounds,
                                                new_bounds,
                                            }],
                                        ));
                                    }
                                }
                                if let Some(drag) = self.drag_state.take() {
                                    let page_id = self.active_page().id;
                                    let mut ops = Vec::new();
                                    for (id, old_bounds) in drag.initial_bounds {
                                        if let Some(n) = self.active_page_mut().nodes.get_mut(&id)
                                            && n.bounds != old_bounds
                                        {
                                            n.position_locked = true;
                                            ops.push(PatchOp::SetNodeBounds {
                                                page_id,
                                                node_id: id,
                                                old_bounds,
                                                new_bounds: n.bounds,
                                            });
                                        }
                                    }
                                    if let Some(new_parent) = self.drop_target_boundary.take()
                                        && let Some(n) =
                                            self.active_page_mut().nodes.get_mut(&drag.anchor_node)
                                        && !n.kind.is_boundary()
                                        && n.parent != Some(new_parent)
                                    {
                                        let old_parent = n.parent;
                                        n.parent = Some(new_parent);
                                        ops.push(PatchOp::ReparentNode {
                                            page_id,
                                            node_id: drag.anchor_node,
                                            old_parent,
                                            new_parent: Some(new_parent),
                                        });
                                    }
                                    self.history
                                        .push_applied(Transaction::new("Move selection", ops));
                                }
                                self.active_guides.clear();
                                self.drop_target_boundary = None;
                            } else if response.clicked()
                                && let Some(wpt) = world_cursor
                            {
                                let clicked_handle = self.selected_nodes.len() == 1
                                    && self
                                        .selected_nodes
                                        .iter()
                                        .next()
                                        .and_then(|id| self.active_page().nodes.get(id))
                                        .is_some_and(|n| {
                                            hit_test_resize_handle(n.bounds, wpt, handle_tolerance)
                                                .is_some()
                                        });
                                if !clicked_handle {
                                    self.selected_nodes.clear();
                                    if let Some(HitTarget::Node(nid)) = spatial.hit_test(
                                        self.active_page(),
                                        wpt,
                                        8.0 / self.camera.zoom,
                                    ) {
                                        self.selected_nodes.insert(nid);
                                    }
                                }
                            }
                        }
                        ActiveTool::Connect => {
                            if response.clicked()
                                && let Some(wpt) = world_cursor
                                && let Some(HitTarget::Node(nid)) = spatial.hit_test(
                                    self.active_page(),
                                    wpt,
                                    8.0 / self.camera.zoom,
                                )
                            {
                                if let Some(src) = self.connect_source.take() {
                                    if src != nid {
                                        let page_id = self.active_page().id;
                                        let layer = self
                                            .active_page()
                                            .default_layer_id(LayerKind::Architecture);
                                        let conn = Connector::new(layer, src, nid);
                                        let _ = self.history.execute(
                                            &mut self.doc,
                                            Transaction::new(
                                                "Connect nodes",
                                                vec![PatchOp::InsertConnector {
                                                    page_id,
                                                    connector: conn,
                                                }],
                                            ),
                                        );
                                        route_all_connectors(self.active_page_mut());
                                    }
                                } else {
                                    self.connect_source = Some(nid);
                                }
                            }
                        }
                        ActiveTool::Pen | ActiveTool::Highlighter | ActiveTool::FreehandArrow => {
                            let ftool = match self.tool {
                                ActiveTool::Highlighter => FreehandTool::Highlighter,
                                ActiveTool::FreehandArrow => FreehandTool::Arrow,
                                _ => FreehandTool::Pen,
                            };
                            let color = if ftool == FreehandTool::Highlighter {
                                ColorRgba::new(250, 204, 21, 110)
                            } else {
                                self.ink_color
                            };
                            let width = if ftool == FreehandTool::Highlighter {
                                self.ink_width * 2.5
                            } else {
                                self.ink_width
                            };
                            if response.dragged_by(PointerButton::Primary)
                                && let Some(wpt) = world_cursor
                            {
                                self.live_stroke_samples.push(StrokeSample {
                                    x: wpt.x,
                                    y: wpt.y,
                                    pressure: None,
                                });
                                let filtered = filter_jitter(
                                    &self.live_stroke_samples,
                                    1.5 / self.camera.zoom,
                                );
                                self.live_stroke_outline =
                                    build_stroke_outline(&filtered, ftool, width);
                            } else if response.drag_stopped()
                                && !self.live_stroke_samples.is_empty()
                            {
                                let filtered = filter_jitter(
                                    &self.live_stroke_samples,
                                    1.5 / self.camera.zoom,
                                );
                                let outline = build_stroke_outline(&filtered, ftool, width);
                                let page_id = self.active_page().id;
                                let layer_id =
                                    self.active_page().default_layer_id(LayerKind::Sketch);
                                let stroke = FreehandStroke {
                                    id: StrokeId::new(),
                                    layer_id,
                                    tool: ftool,
                                    color,
                                    base_width: width,
                                    samples: filtered,
                                    outline,
                                };
                                let _ = self.history.execute(
                                    &mut self.doc,
                                    Transaction::new(
                                        "Freehand stroke",
                                        vec![PatchOp::InsertStroke { page_id, stroke }],
                                    ),
                                );
                                self.live_stroke_samples.clear();
                                self.live_stroke_outline.clear();
                            }
                        }
                        ActiveTool::Eraser => {
                            if (response.clicked() || response.dragged_by(PointerButton::Primary))
                                && let Some(wpt) = world_cursor
                                && let Some(HitTarget::Stroke(sid)) = spatial.hit_test(
                                    self.active_page(),
                                    wpt,
                                    10.0 / self.camera.zoom,
                                )
                            {
                                let page_id = self.active_page().id;
                                if let Some(tx) = arc_core::history::build_delete_stroke_tx(
                                    &self.doc, page_id, sid,
                                ) {
                                    let _ = self.history.execute(&mut self.doc, tx);
                                }
                            }
                        }
                    }
                }

                // Draw Canvas
                let painter = ui.painter_at(rect);
                let live_color = if self.tool == ActiveTool::Highlighter {
                    ColorRgba::new(250, 204, 21, 110)
                } else {
                    self.ink_color
                };
                let overlay = RenderOverlay {
                    selected_nodes: &self.selected_nodes,
                    selected_strokes: &self.selected_strokes,
                    active_guides: &self.active_guides,
                    drop_target_boundary: self.drop_target_boundary,
                    active_resize_handle: self.hovered_resize_handle,
                    live_stroke_outline: &self.live_stroke_outline,
                    live_stroke_color: live_color,
                    background: self.canvas_bg,
                };
                let page_idx = self
                    .active_page_idx
                    .min(self.doc.pages.len().saturating_sub(1));
                let target = RenderTarget {
                    ctx: &ctx,
                    painter: &painter,
                    canvas_rect: rect,
                    camera: self.camera,
                };
                draw_page(
                    &target,
                    &self.doc.pages[page_idx],
                    &spatial,
                    &self.catalog,
                    &mut self.texture_cache,
                    &overlay,
                );

                // Live dimensions badge while resizing a box or node.
                if let Some(rs) = &self.resize_state
                    && let Some(node) = self.doc.pages[page_idx].nodes.get(&rs.node_id)
                {
                    let screen_br = self.camera.world_to_screen(
                        Point64::new(node.bounds.max_x(), node.bounds.max_y()),
                        origin,
                    );
                    painter.text(
                        egui::Pos2::new(screen_br.x as f32 + 10.0, screen_br.y as f32 + 10.0),
                        egui::Align2::LEFT_TOP,
                        format!("{:.0} × {:.0}", node.bounds.width, node.bounds.height),
                        egui::FontId::proportional(12.0),
                        Color32::from_rgb(59, 130, 246),
                    );
                }

                // Visual cue when Connect tool has selected a source node
                if self.connect_source.is_some() {
                    painter.text(
                        rect.left_top() + Vec2::new(12.0, 12.0),
                        egui::Align2::LEFT_TOP,
                        "Connect Mode: Click destination node...",
                        egui::FontId::proportional(13.0),
                        Color32::from_rgb(59, 130, 246),
                    );
                }
            });
    }
}

const fn min_node_size(is_boundary: bool) -> (f64, f64) {
    if is_boundary {
        (120.0, 80.0)
    } else {
        (32.0, 32.0)
    }
}

const fn resize_cursor_icon(handle: ResizeHandle) -> CursorIcon {
    match handle {
        ResizeHandle::NorthWest | ResizeHandle::SouthEast => CursorIcon::ResizeNwSe,
        ResizeHandle::NorthEast | ResizeHandle::SouthWest => CursorIcon::ResizeNeSw,
        ResizeHandle::North | ResizeHandle::South => CursorIcon::ResizeVertical,
        ResizeHandle::East | ResizeHandle::West => CursorIcon::ResizeHorizontal,
    }
}
