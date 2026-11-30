//! `arc-ui` — Shared cross-platform (`Linux` + `WASM`) `eframe::App` shell for The Arc.

use std::collections::HashSet;

use arc_assets::IconCatalog;
use arc_core::{
    BoundaryKind, CanvasBackground, ColorRgba, Connector, Document, FreehandStroke, FreehandTool,
    HistoryStack, IconRef, LayerKind, Node, NodeId, NodeKind, Page, PatchOp, Point64, Rect64,
    StrokeId, StrokeSample, Transaction, build_delete_nodes_tx,
};
use arc_geom::{
    Camera, GuideLine, HitTarget, ResizeHandle, ResizeSnapOptions, SpatialIndex,
    apply_resize_smooth, build_stroke_outline, filter_jitter, hit_test_resize_handle, snap_bounds,
};
use arc_render::{IconTextureCache, RenderOverlay, RenderTarget, draw_page};
use arc_routing::{route_all_connectors, route_connectors_touching};
use egui::{
    Align2, Color32, ComboBox, CursorIcon, FontId, Key, Modifiers, PointerButton, Pos2, Rect,
    Sense, Stroke, StrokeKind, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Select,
    Connect,
    Pen,
    Highlighter,
    FreehandArrow,
    Eraser,
}

/// User-selectable snapping granularity so resizing and dragging stay liquid-smooth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapGranularity {
    Smooth1px,
    Fine4px,
    Medium8px,
    Grid16px,
}

impl SnapGranularity {
    #[must_use]
    pub const fn step(self) -> f64 {
        match self {
            Self::Smooth1px => 1.0,
            Self::Fine4px => 4.0,
            Self::Medium8px => 8.0,
            Self::Grid16px => 16.0,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Smooth1px => "Smooth (1px)",
            Self::Fine4px => "Fine (4px)",
            Self::Medium8px => "Medium (8px)",
            Self::Grid16px => "Grid (16px)",
        }
    }
}

#[derive(Debug, Clone)]
enum PaletteDragPayload {
    Icon {
        icon_ref: IconRef,
        display_name: String,
    },
    Boundary {
        kind: BoundaryKind,
    },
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
    /// Exact pointer offset from the handle center at drag start — eliminates initial jump!
    grab_offset: Point64,
}

pub struct ArcApp {
    pub doc: Document,
    pub active_page_idx: usize,
    pub history: HistoryStack,
    pub catalog: IconCatalog,
    pub camera: Camera,
    pub tool: ActiveTool,
    pub snap_granularity: SnapGranularity,
    pub selected_nodes: HashSet<NodeId>,
    pub selected_strokes: HashSet<StrokeId>,
    pub active_guides: Vec<GuideLine>,
    pub drop_target_boundary: Option<NodeId>,
    pub connect_source: Option<NodeId>,
    pub search_query: String,
    pub selected_pack_filter: String,
    pub right_browser_category: String,
    pub right_browser_selected_icon: Option<IconRef>,
    pub show_library_manager: bool,
    pub status_message: String,
    pub dark_ui: bool,
    applied_dark_ui: Option<bool>,
    pub canvas_bg: CanvasBackground,
    pub ink_color: ColorRgba,
    pub ink_width: f32,
    drag_state: Option<DragState>,
    resize_state: Option<ResizeState>,
    palette_drag: Option<PaletteDragPayload>,
    hovered_resize_handle: Option<ResizeHandle>,
    live_stroke_samples: Vec<StrokeSample>,
    live_stroke_outline: Vec<Point64>,
    texture_cache: IconTextureCache,
    cached_spatial: Option<(usize, SpatialIndex)>,
    spatial_dirty: bool,
}

impl Default for ArcApp {
    fn default() -> Self {
        let mut doc = Document::new("Azure Hub-Spoke Starter");
        let layer = doc.pages[0].default_layer_id(LayerKind::Architecture);

        let vnet = Node::new_boundary(
            layer,
            BoundaryKind::VirtualNetwork,
            "vnet-hub-eastus (10.0.0.0/16)",
            Rect64::new(64.0, 64.0, 620.0, 360.0),
        );
        let vnet_id = vnet.id;
        doc.pages[0].nodes.insert(vnet_id, vnet);

        let mut subnet = Node::new_boundary(
            layer,
            BoundaryKind::Subnet,
            "snet-workload (10.0.1.0/24)",
            Rect64::new(248.0, 124.0, 408.0, 268.0),
        );
        subnet.parent = Some(vnet_id);
        let subnet_id = subnet.id;
        doc.pages[0].nodes.insert(subnet_id, subnet);

        let mut gw = Node::new_icon(
            layer,
            "App Gateway (WAF)",
            IconRef::new("networking", "application-gateways"),
            Rect64::new(112.0, 212.0, 64.0, 64.0),
        );
        gw.parent = Some(vnet_id);
        let gw_id = gw.id;
        doc.pages[0].nodes.insert(gw_id, gw);

        let mut aks = Node::new_icon(
            layer,
            "AKS Cluster",
            IconRef::new("cloud-arch", "kubernetes-services"),
            Rect64::new(304.0, 212.0, 64.0, 64.0),
        );
        aks.parent = Some(subnet_id);
        let aks_id = aks.id;
        doc.pages[0].nodes.insert(aks_id, aks);

        let mut sql = Node::new_icon(
            layer,
            "Azure SQL",
            IconRef::new("cloud-arch", "sql-database"),
            Rect64::new(520.0, 212.0, 64.0, 64.0),
        );
        sql.parent = Some(subnet_id);
        let sql_id = sql.id;
        doc.pages[0].nodes.insert(sql_id, sql);

        let c1 = Connector::new(layer, gw_id, aks_id);
        let c2 = Connector::new(layer, aks_id, sql_id);
        doc.pages[0].connectors.insert(c1.id, c1);
        doc.pages[0].connectors.insert(c2.id, c2);
        route_all_connectors(&mut doc.pages[0]);

        let catalog = IconCatalog::with_starter_pack();
        let total = catalog.total_enabled_icons();

        Self {
            doc,
            active_page_idx: 0,
            history: HistoryStack::new(256),
            catalog,
            camera: Camera::default(),
            tool: ActiveTool::Select,
            snap_granularity: SnapGranularity::Smooth1px,
            selected_nodes: HashSet::new(),
            selected_strokes: HashSet::new(),
            active_guides: Vec::new(),
            drop_target_boundary: None,
            connect_source: None,
            search_query: String::new(),
            selected_pack_filter: "all".to_string(),
            right_browser_category: "Compute".to_string(),
            right_browser_selected_icon: Some(IconRef::new("cloud-arch", "virtual-machine")),
            show_library_manager: false,
            status_message: format!(
                "Loaded {total} built-in open symbols — drag onto canvas or double-click to place."
            ),
            dark_ui: true,
            applied_dark_ui: None,
            canvas_bg: CanvasBackground::Light,
            ink_color: ColorRgba::new(239, 68, 68, 230),
            ink_width: 5.0,
            drag_state: None,
            resize_state: None,
            palette_drag: None,
            hovered_resize_handle: None,
            live_stroke_samples: Vec::new(),
            live_stroke_outline: Vec::new(),
            texture_cache: IconTextureCache::default(),
            cached_spatial: None,
            spatial_dirty: true,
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

    fn ensure_spatial_index(&mut self) {
        let idx = self
            .active_page_idx
            .min(self.doc.pages.len().saturating_sub(1));
        let needs_rebuild = self.spatial_dirty
            || self
                .cached_spatial
                .as_ref()
                .is_none_or(|(cached_idx, _)| *cached_idx != idx);
        if needs_rebuild {
            let built = SpatialIndex::build(&self.doc.pages[idx]);
            self.cached_spatial = Some((idx, built));
            self.spatial_dirty = false;
        }
    }

    fn spawn_icon_at(&mut self, iref: IconRef, label: String, world_center: Point64) {
        let page_id = self.active_page().id;
        let layer = self.active_page().default_layer_id(LayerKind::Architecture);
        let mut node = Node::new_icon(
            layer,
            label,
            iref,
            Rect64::new(world_center.x - 32.0, world_center.y - 32.0, 64.0, 64.0),
        );
        self.ensure_spatial_index();
        if let Some((_, spatial)) = &self.cached_spatial {
            node.parent = spatial.deepest_boundary_at(self.active_page(), world_center, node.id);
        }
        let nid = node.id;
        let _ = self.history.execute(
            &mut self.doc,
            Transaction::new("Insert asset", vec![PatchOp::InsertNode { page_id, node }]),
        );
        self.selected_nodes.clear();
        self.selected_nodes.insert(nid);
        self.spatial_dirty = true;
    }

    fn spawn_boundary_at(&mut self, kind: BoundaryKind, world_center: Point64) {
        let page_id = self.active_page().id;
        let layer = self.active_page().default_layer_id(LayerKind::Architecture);
        let mut node = Node::new_boundary(
            layer,
            kind,
            kind.display_label(),
            Rect64::new(world_center.x - 160.0, world_center.y - 110.0, 320.0, 220.0),
        );
        self.ensure_spatial_index();
        if let Some((_, spatial)) = &self.cached_spatial {
            node.parent = spatial.deepest_boundary_at(self.active_page(), world_center, node.id);
        }
        let nid = node.id;
        let _ = self.history.execute(
            &mut self.doc,
            Transaction::new(
                "Insert boundary",
                vec![PatchOp::InsertNode { page_id, node }],
            ),
        );
        self.selected_nodes.clear();
        self.selected_nodes.insert(nid);
        self.spatial_dirty = true;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_native_zip_importer(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Import Icon Library (.zip)")
            .add_filter("ZIP Icon Pack", &["zip"])
            .pick_file()
        {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("custom-pack.zip")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let pack_id = if name.to_ascii_lowercase().contains("azure") {
                        "azure-public"
                    } else {
                        "user-pack"
                    };
                    match self.catalog.import_zip_bytes(pack_id, &name, &bytes) {
                        Ok(count) => {
                            self.status_message =
                                format!("Imported {count} SVG symbols from {name}!");
                        }
                        Err(e) => {
                            self.status_message = format!("ZIP import error: {e}");
                        }
                    }
                }
                Err(e) => {
                    self.status_message = format!("Failed to read {}: {e}", path.display());
                }
            }
        }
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
        let mut mutated = false;
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(Key::Z) {
                if i.modifiers.shift {
                    let _ = self.history.redo(&mut self.doc);
                } else {
                    let _ = self.history.undo(&mut self.doc);
                }
                route_all_connectors(self.active_page_mut());
                mutated = true;
            }
            if i.modifiers.command && i.key_pressed(Key::Y) {
                let _ = self.history.redo(&mut self.doc);
                route_all_connectors(self.active_page_mut());
                mutated = true;
            }
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                let page_id = self.active_page().id;
                let ids: Vec<_> = self.selected_nodes.iter().copied().collect();
                if let Some(tx) = build_delete_nodes_tx(&self.doc, page_id, &ids) {
                    let _ = self.history.execute(&mut self.doc, tx);
                    self.selected_nodes.clear();
                    mutated = true;
                }
            }
        });
        if mutated {
            self.spatial_dirty = true;
        }
    }

    fn draw_library_manager_window(&mut self, ctx: &egui::Context) {
        if !self.show_library_manager {
            return;
        }
        let mut open = self.show_library_manager;
        egui::Window::new("Asset Library Manager (Open Source & BYOI)")
            .open(&mut open)
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Active Symbols: {} across {} libraries",
                    self.catalog.total_enabled_icons(),
                    self.catalog.enabled_packs.len()
                ));
                ui.separator();

                let pack_meta: Vec<(String, String, usize, String)> = self
                    .catalog
                    .packs
                    .values()
                    .map(|p| {
                        (
                            p.pack_id.clone(),
                            p.display_name.clone(),
                            p.icons.len(),
                            p.license_note.clone(),
                        )
                    })
                    .collect();

                for (pid, dname, count, license) in pack_meta {
                    let mut enabled = self.catalog.enabled_packs.contains(&pid);
                    if ui
                        .checkbox(&mut enabled, format!("{dname} ({count} symbols)"))
                        .changed()
                    {
                        if enabled {
                            self.catalog.enabled_packs.insert(pid);
                        } else {
                            self.catalog.enabled_packs.remove(&pid);
                        }
                    }
                    ui.indent(&dname, |ui| {
                        ui.small(license);
                    });
                }

                ui.separator();
                ui.label("Bring Your Own Icons (Azure Official .zip, Cisco, CNCF, Custom SVGs):");
                ui.horizontal(|ui| {
                    #[cfg(not(target_arch = "wasm32"))]
                    if ui.button("Import .zip Pack...").clicked() {
                        self.open_native_zip_importer();
                    }
                    ui.small("Or drag & drop any .zip pack onto the window.");
                });
            });
        self.show_library_manager = open;
    }

    fn draw_left_stencil_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::left("arc_palette")
            .default_size(255.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Asset Libraries");
                    if ui.small_button("Libraries...").clicked() {
                        self.show_library_manager = true;
                    }
                });

                // Library filter dropdown (pure filter — never spawns onto diagram!)
                let selected_label = if self.selected_pack_filter == "all" {
                    format!("All Enabled ({})", self.catalog.total_enabled_icons())
                } else {
                    self.catalog
                        .packs
                        .get(&self.selected_pack_filter)
                        .map_or_else(|| "All Enabled".into(), |p| p.display_name.clone())
                };
                ComboBox::from_id_salt("left_pack_filter")
                    .selected_text(selected_label)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.selected_pack_filter,
                            "all".to_string(),
                            format!("All Enabled ({})", self.catalog.total_enabled_icons()),
                        );
                        for (pid, pack) in &self.catalog.packs {
                            if self.catalog.enabled_packs.contains(pid) {
                                ui.selectable_value(
                                    &mut self.selected_pack_filter,
                                    pid.clone(),
                                    format!("{} ({})", pack.display_name, pack.icons.len()),
                                );
                            }
                        }
                    });

                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("Search (aks, vnet, sql, fw, vpn...)"),
                );
                ui.small("Drag onto canvas or double-click to insert.");
                ui.separator();

                let default_drop =
                    Point64::new(self.camera.pan.x + 280.0, self.camera.pan.y + 200.0);
                let mut to_spawn_icon: Option<(IconRef, String)> = None;
                let mut to_spawn_boundary: Option<BoundaryKind> = None;

                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Collapsible Category 0: Semantic Boundaries & Scopes
                    if self.search_query.trim().is_empty() {
                        egui::CollapsingHeader::new("Boundaries & Scopes (8)")
                            .default_open(true)
                            .show(ui, |ui| {
                                for kind in [
                                    BoundaryKind::ManagementGroup,
                                    BoundaryKind::Subscription,
                                    BoundaryKind::ResourceGroup,
                                    BoundaryKind::VirtualNetwork,
                                    BoundaryKind::Subnet,
                                    BoundaryKind::AvailabilityZone,
                                    BoundaryKind::Region,
                                    BoundaryKind::OnPremises,
                                ] {
                                    let resp = ui.add(
                                        egui::Button::new(format!(
                                            "[Box] {}",
                                            kind.display_label()
                                        ))
                                        .sense(Sense::click_and_drag())
                                        .min_size(Vec2::new(ui.available_width(), 26.0)),
                                    );
                                    if resp.drag_started() {
                                        self.palette_drag =
                                            Some(PaletteDragPayload::Boundary { kind });
                                    }
                                    if resp.double_clicked() {
                                        to_spawn_boundary = Some(kind);
                                    }
                                    resp.on_hover_text(
                                        "Drag onto canvas to place, or double-click to insert",
                                    );
                                }
                            });
                    }

                    // Group matching icons into expandable category accordions!
                    let query = self.search_query.trim().to_string();
                    let pack_filter = self.selected_pack_filter.clone();
                    let grouped: Vec<(String, Vec<(IconRef, String)>)> = if query.is_empty() {
                        self.catalog
                            .by_category()
                            .into_iter()
                            .filter_map(|(cat, entries)| {
                                let filtered: Vec<(IconRef, String)> = entries
                                    .into_iter()
                                    .filter(|e| pack_filter == "all" || e.pack_id == pack_filter)
                                    .map(|e| (e.icon_ref(), e.display_name.clone()))
                                    .collect();
                                (!filtered.is_empty()).then_some((cat, filtered))
                            })
                            .collect()
                    } else {
                        let hits: Vec<(IconRef, String)> = self
                            .catalog
                            .search(&query, 80)
                            .into_iter()
                            .filter(|e| pack_filter == "all" || e.pack_id == pack_filter)
                            .map(|e| (e.icon_ref(), e.display_name.clone()))
                            .collect();
                        vec![(format!("Search Results ({})", hits.len()), hits)]
                    };

                    for (idx, (cat_name, items)) in grouped.into_iter().enumerate() {
                        let header = if query.is_empty() {
                            format!("{cat_name} ({})", items.len())
                        } else {
                            cat_name
                        };
                        egui::CollapsingHeader::new(header)
                            .default_open(idx < 3 || !query.is_empty())
                            .show(ui, |ui| {
                                for (iref, display) in items {
                                    ui.horizontal(|ui| {
                                        if let Some(tex) = self.texture_cache.get_or_rasterize(
                                            ctx,
                                            &self.catalog,
                                            &iref,
                                            64.0,
                                        ) {
                                            ui.image((tex.id(), Vec2::splat(22.0)));
                                        }
                                        let resp = ui.add(
                                            egui::Button::new(&display)
                                                .sense(Sense::click_and_drag())
                                                .min_size(Vec2::new(
                                                    (ui.available_width() - 4.0).max(80.0),
                                                    26.0,
                                                )),
                                        );
                                        if resp.drag_started() {
                                            self.palette_drag = Some(PaletteDragPayload::Icon {
                                                icon_ref: iref.clone(),
                                                display_name: display.clone(),
                                            });
                                        }
                                        if resp.double_clicked() {
                                            to_spawn_icon = Some((iref, display));
                                        }
                                        resp.on_hover_text(
                                            "Drag onto canvas to place at cursor, or double-click",
                                        );
                                    });
                                }
                            });
                    }
                });

                if let Some((iref, name)) = to_spawn_icon {
                    self.spawn_icon_at(iref, name, default_drop);
                }
                if let Some(kind) = to_spawn_boundary {
                    self.spawn_boundary_at(kind, default_drop);
                }
            });
    }

    fn draw_right_inspector_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::right("arc_inspector")
            .default_size(265.0)
            .show(ui, |ui| {
                ui.heading("Inspector");

                let all_icons: Vec<(IconRef, String, String)> = self
                    .catalog
                    .by_category()
                    .into_iter()
                    .flat_map(|(cat, list)| {
                        list.into_iter()
                            .map(move |e| (e.icon_ref(), e.display_name.clone(), cat.clone()))
                    })
                    .collect();

                if let Some(&sel_id) = self.selected_nodes.iter().next() {
                    let mut geometry_changed = false;
                    if let Some(node) = self.active_page_mut().nodes.get_mut(&sel_id) {
                        ui.label("Label:");
                        ui.text_edit_singleline(&mut node.label);

                        // Right-hand dropdown to change the selected node's Asset / Boundary Type in-place!
                        match &mut node.kind {
                            NodeKind::Boundary(bkind) => {
                                ui.label("Boundary Type:");
                                let mut current = *bkind;
                                ComboBox::from_id_salt("inspector_boundary_kind")
                                    .selected_text(current.display_label())
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        for k in [
                                            BoundaryKind::ManagementGroup,
                                            BoundaryKind::Subscription,
                                            BoundaryKind::ResourceGroup,
                                            BoundaryKind::VirtualNetwork,
                                            BoundaryKind::Subnet,
                                            BoundaryKind::AvailabilityZone,
                                            BoundaryKind::Region,
                                            BoundaryKind::OnPremises,
                                            BoundaryKind::GenericGroup,
                                        ] {
                                            ui.selectable_value(&mut current, k, k.display_label());
                                        }
                                    });
                                if current != *bkind {
                                    *bkind = current;
                                    node.style.stroke = current.default_stroke();
                                    node.style.fill = current.default_fill();
                                    node.style.dashed = matches!(
                                        current,
                                        BoundaryKind::ResourceGroup | BoundaryKind::Subnet
                                    );
                                }
                            }
                            _ => {
                                ui.label("Symbol / Asset Type:");
                                let current_label = node
                                    .icon_ref
                                    .as_ref()
                                    .and_then(|r| {
                                        all_icons
                                            .iter()
                                            .find(|(ir, _, _)| ir == r)
                                            .map(|(_, n, _)| n.clone())
                                    })
                                    .unwrap_or_else(|| "Custom / Placeholder".to_string());
                                ComboBox::from_id_salt("inspector_icon_kind")
                                    .selected_text(current_label)
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        for (ir, dname, cat) in &all_icons {
                                            let selected = node.icon_ref.as_ref() == Some(ir);
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    format!("{dname} ({cat})"),
                                                )
                                                .clicked()
                                            {
                                                node.icon_ref = Some(ir.clone());
                                            }
                                        }
                                    });
                            }
                        }

                        ui.checkbox(&mut node.position_locked, "Lock Position (IaC Diff)");
                        let (min_w, min_h) = min_node_size(node.kind.is_boundary());
                        ui.horizontal(|ui| {
                            ui.label("X:");
                            let rx = ui.add(
                                egui::DragValue::new(&mut node.bounds.x)
                                    .speed(1.0)
                                    .max_decimals(0),
                            );
                            ui.label("Y:");
                            let ry = ui.add(
                                egui::DragValue::new(&mut node.bounds.y)
                                    .speed(1.0)
                                    .max_decimals(0),
                            );
                            if rx.changed() || ry.changed() {
                                node.position_locked = true;
                                geometry_changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("W:");
                            let rw = ui.add(
                                egui::DragValue::new(&mut node.bounds.width)
                                    .speed(1.0)
                                    .range(min_w..=10_000.0)
                                    .max_decimals(0),
                            );
                            ui.label("H:");
                            let rh = ui.add(
                                egui::DragValue::new(&mut node.bounds.height)
                                    .speed(1.0)
                                    .range(min_h..=10_000.0)
                                    .max_decimals(0),
                            );
                            if rw.changed() || rh.changed() {
                                node.position_locked = true;
                                geometry_changed = true;
                            }
                        });
                    }
                    if geometry_changed {
                        route_connectors_touching(self.active_page_mut(), &[sel_id]);
                        self.spatial_dirty = true;
                    }
                } else {
                    ui.weak("Select a node or boundary on the canvas to inspect or swap its type.");
                }

                // Right-Hand Dropdown Asset Picker (Browses categories via dropdown WITHOUT dumping
                // onto the diagram until you explicitly click "Add Selected Asset" or drag it!)
                ui.separator();
                ui.heading("Quick Asset Picker");
                let by_cat = self.catalog.by_category();
                let cat_names: Vec<String> = by_cat.keys().cloned().collect();
                if !cat_names.is_empty() && !cat_names.contains(&self.right_browser_category) {
                    self.right_browser_category = cat_names[0].clone();
                }

                ui.label("Category:");
                ComboBox::from_id_salt("right_category_dropdown")
                    .selected_text(&self.right_browser_category)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for cname in &cat_names {
                            if ui
                                .selectable_value(
                                    &mut self.right_browser_category,
                                    cname.clone(),
                                    cname,
                                )
                                .clicked()
                                && let Some(first) = by_cat.get(cname).and_then(|v| v.first())
                            {
                                self.right_browser_selected_icon = Some(first.icon_ref());
                            }
                        }
                    });

                let cat_items: Vec<(IconRef, String)> = by_cat
                    .get(&self.right_browser_category)
                    .map(|list| {
                        list.iter()
                            .map(|e| (e.icon_ref(), e.display_name.clone()))
                            .collect()
                    })
                    .unwrap_or_default();

                if !cat_items.is_empty()
                    && self
                        .right_browser_selected_icon
                        .as_ref()
                        .is_none_or(|cur| !cat_items.iter().any(|(ir, _)| ir == cur))
                {
                    self.right_browser_selected_icon = Some(cat_items[0].0.clone());
                }

                let cur_asset_name = self
                    .right_browser_selected_icon
                    .as_ref()
                    .and_then(|cur| cat_items.iter().find(|(ir, _)| ir == cur))
                    .map_or_else(|| "Select asset...".to_string(), |(_, n)| n.clone());

                ui.label("Asset Type:");
                ComboBox::from_id_salt("right_asset_dropdown")
                    .selected_text(&cur_asset_name)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for (ir, dname) in &cat_items {
                            ui.selectable_value(
                                &mut self.right_browser_selected_icon,
                                Some(ir.clone()),
                                dname,
                            );
                        }
                    });

                let mut spawn_from_right: Option<(IconRef, String)> = None;
                if let Some(sel_ref) = &self.right_browser_selected_icon {
                    let sel_ref_cloned = sel_ref.clone();
                    ui.horizontal(|ui| {
                        if let Some(tex) = self.texture_cache.get_or_rasterize(
                            ctx,
                            &self.catalog,
                            &sel_ref_cloned,
                            64.0,
                        ) {
                            ui.image((tex.id(), Vec2::splat(28.0)));
                        }
                        let btn = egui::Button::new("Drag or Click to Add")
                            .sense(Sense::click_and_drag());
                        let resp = ui.add(btn);
                        if resp.drag_started() {
                            self.palette_drag = Some(PaletteDragPayload::Icon {
                                icon_ref: sel_ref_cloned.clone(),
                                display_name: cur_asset_name.clone(),
                            });
                        }
                        if resp.clicked() {
                            spawn_from_right = Some((sel_ref_cloned, cur_asset_name.clone()));
                        }
                    });
                }
                if let Some((ir, name)) = spawn_from_right {
                    let center = Point64::new(self.camera.pan.x + 300.0, self.camera.pan.y + 220.0);
                    self.spawn_icon_at(ir, name, center);
                }

                ui.separator();
                ui.heading("Layers");
                for layer in &mut self.active_page_mut().layers {
                    ui.checkbox(&mut layer.visible, &layer.name);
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
    }
}

impl eframe::App for ArcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Only apply visuals when changed — avoids invalidating egui style/tessellation every frame!
        if self.applied_dark_ui != Some(self.dark_ui) {
            if self.dark_ui {
                ctx.set_visuals(egui::Visuals::dark());
            } else {
                ctx.set_visuals(egui::Visuals::light());
            }
            self.applied_dark_ui = Some(self.dark_ui);
        }

        self.texture_cache.begin_frame();
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);
        self.draw_library_manager_window(&ctx);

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

                let mut snap_on = self.active_page().grid.snap_enabled;
                if ui.checkbox(&mut snap_on, "Snap").changed() {
                    self.active_page_mut().grid.snap_enabled = snap_on;
                }
                ComboBox::from_id_salt("snap_granularity")
                    .selected_text(self.snap_granularity.label())
                    .width(115.0)
                    .show_ui(ui, |ui| {
                        for g in [
                            SnapGranularity::Smooth1px,
                            SnapGranularity::Fine4px,
                            SnapGranularity::Medium8px,
                            SnapGranularity::Grid16px,
                        ] {
                            ui.selectable_value(&mut self.snap_granularity, g, g.label());
                        }
                    });

                let mut grid_vis = self.active_page().grid.visible;
                if ui.checkbox(&mut grid_vis, "Grid").changed() {
                    self.active_page_mut().grid.visible = grid_vis;
                }

                if ui.button("Auto-Route").clicked() {
                    route_all_connectors(self.active_page_mut());
                }
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    let _ = self.history.undo(&mut self.doc);
                    route_all_connectors(self.active_page_mut());
                    self.spatial_dirty = true;
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    let _ = self.history.redo(&mut self.doc);
                    route_all_connectors(self.active_page_mut());
                    self.spatial_dirty = true;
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
                        self.spatial_dirty = true;
                    }
                }
                if ui.button("+ Page").clicked() {
                    let n = self.doc.pages.len() + 1;
                    self.doc.pages.push(Page::new(format!("Page {n}")));
                    self.active_page_idx = self.doc.pages.len() - 1;
                    self.spatial_dirty = true;
                }
                ui.separator();
                ui.label(format!("Zoom: {:.0}%", self.camera.zoom * 100.0));
                ui.separator();
                ui.label(&self.status_message);
            });
        });

        self.draw_left_stencil_panel(ui, &ctx);
        self.draw_right_inspector_panel(ui, &ctx);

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

                // Handle Drag-and-Drop from Asset Library onto Canvas!
                let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
                let pointer_released = ctx.input(|i| i.pointer.any_released());
                if pointer_released
                    && let Some(payload) = self.palette_drag.take()
                    && let Some(p) = pointer_pos
                    && rect.contains(p)
                {
                    let drop_world = self
                        .camera
                        .screen_to_world(Point64::new(f64::from(p.x), f64::from(p.y)), origin);
                    match payload {
                        PaletteDragPayload::Icon {
                            icon_ref,
                            display_name,
                        } => self.spawn_icon_at(icon_ref, display_name, drop_world),
                        PaletteDragPayload::Boundary { kind } => {
                            self.spawn_boundary_at(kind, drop_world);
                        }
                    }
                }

                self.ensure_spatial_index();
                let alt_bypass = ctx.input(|i| i.modifiers.contains(Modifiers::ALT));
                let shift_held = ctx.input(|i| i.modifiers.contains(Modifiers::SHIFT));
                let world_cursor = pointer_pos.map(|p| {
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
                        && let Some(hw) = world_cursor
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
                if !space_held && self.palette_drag.is_none() {
                    match self.tool {
                        ActiveTool::Select => {
                            if response.drag_started_by(PointerButton::Primary)
                                && let Some(wpt) = world_cursor
                            {
                                let started_resize = if self.selected_nodes.len() == 1
                                    && let Some(&sel_id) = self.selected_nodes.iter().next()
                                    && let Some(node) = self.active_page().nodes.get(&sel_id)
                                    && let Some(handle) =
                                        hit_test_resize_handle(node.bounds, wpt, handle_tolerance)
                                {
                                    let hpos = handle.world_position(node.bounds);
                                    self.resize_state = Some(ResizeState {
                                        node_id: sel_id,
                                        handle,
                                        initial_bounds: node.bounds,
                                        grab_offset: Point64::new(wpt.x - hpos.x, wpt.y - hpos.y),
                                    });
                                    true
                                } else {
                                    false
                                };

                                if !started_resize {
                                    let hit = self.cached_spatial.as_ref().and_then(|(_, sp)| {
                                        sp.hit_test(self.active_page(), wpt, 8.0 / self.camera.zoom)
                                    });
                                    match hit {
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
                                let (node_id, handle, initial_bounds, grab_offset) =
                                    (rs.node_id, rs.handle, rs.initial_bounds, rs.grab_offset);
                                let effective =
                                    Point64::new(wpt.x - grab_offset.x, wpt.y - grab_offset.y);
                                let snap_enabled = self.active_page().grid.snap_enabled;
                                let smart_enabled = self.active_page().grid.smart_guides_enabled;
                                let step = if snap_enabled {
                                    self.snap_granularity.step()
                                } else {
                                    0.0
                                };
                                let min_size = self
                                    .active_page()
                                    .nodes
                                    .get(&node_id)
                                    .map_or((32.0, 32.0), |n| min_node_size(n.kind.is_boundary()));
                                let res = apply_resize_smooth(
                                    initial_bounds,
                                    handle,
                                    effective,
                                    min_size,
                                    self.active_page(),
                                    node_id,
                                    ResizeSnapOptions {
                                        snap_step: step,
                                        smart_guides_enabled: smart_enabled,
                                        guide_threshold: 5.0 / self.camera.zoom,
                                        alt_bypass,
                                        keep_aspect: shift_held,
                                    },
                                );
                                self.active_guides = res.guides;
                                let page = self.active_page_mut();
                                if let Some(node) = page.nodes.get_mut(&node_id) {
                                    node.bounds = res.bounds;
                                }
                                route_connectors_touching(page, &[node_id]);
                                ctx.request_repaint();
                            } else if response.dragged_by(PointerButton::Primary)
                                && let Some(wpt) = world_cursor
                                && let Some((anchor_node, start_world, initial)) =
                                    self.drag_state.as_ref().map(|d| {
                                        (d.anchor_node, d.start_world, d.initial_bounds.clone())
                                    })
                            {
                                let raw_dx = wpt.x - start_world.x;
                                let raw_dy = wpt.y - start_world.y;
                                if let Some((_, anchor_init)) =
                                    initial.iter().find(|(id, _)| *id == anchor_node).copied()
                                {
                                    let moving_ids: Vec<NodeId> =
                                        initial.iter().map(|(id, _)| *id).collect();
                                    let cand = anchor_init.translate(raw_dx, raw_dy);
                                    let saved_spacing = self.active_page().grid.spacing;
                                    self.active_page_mut().grid.spacing =
                                        self.snap_granularity.step();
                                    let snapped = snap_bounds(
                                        cand,
                                        self.active_page(),
                                        &moving_ids,
                                        5.0 / self.camera.zoom,
                                        alt_bypass,
                                    );
                                    self.active_page_mut().grid.spacing = saved_spacing;

                                    let dx = snapped.bounds.x - anchor_init.x;
                                    let dy = snapped.bounds.y - anchor_init.y;
                                    self.active_guides = snapped.guides;
                                    self.drop_target_boundary =
                                        self.cached_spatial.as_ref().and_then(|(_, sp)| {
                                            sp.deepest_boundary_at(
                                                self.active_page(),
                                                snapped.bounds.center(),
                                                anchor_node,
                                            )
                                        });
                                    let page = self.active_page_mut();
                                    for (id, orig) in initial {
                                        if let Some(n) = page.nodes.get_mut(&id) {
                                            n.bounds = orig.translate(dx, dy);
                                        }
                                    }
                                    route_connectors_touching(page, &moving_ids);
                                    ctx.request_repaint();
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
                                    self.spatial_dirty = true;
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
                                    self.spatial_dirty = true;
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
                                    let hit = self.cached_spatial.as_ref().and_then(|(_, sp)| {
                                        sp.hit_test(self.active_page(), wpt, 8.0 / self.camera.zoom)
                                    });
                                    if let Some(HitTarget::Node(nid)) = hit {
                                        self.selected_nodes.insert(nid);
                                    }
                                }
                            }
                        }
                        ActiveTool::Connect => {
                            if response.clicked()
                                && let Some(wpt) = world_cursor
                                && let Some(HitTarget::Node(nid)) =
                                    self.cached_spatial.as_ref().and_then(|(_, sp)| {
                                        sp.hit_test(self.active_page(), wpt, 8.0 / self.camera.zoom)
                                    })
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
                                        route_connectors_touching(
                                            self.active_page_mut(),
                                            &[src, nid],
                                        );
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
                                self.spatial_dirty = true;
                            }
                        }
                        ActiveTool::Eraser => {
                            if (response.clicked() || response.dragged_by(PointerButton::Primary))
                                && let Some(wpt) = world_cursor
                                && let Some(HitTarget::Stroke(sid)) =
                                    self.cached_spatial.as_ref().and_then(|(_, sp)| {
                                        sp.hit_test(
                                            self.active_page(),
                                            wpt,
                                            10.0 / self.camera.zoom,
                                        )
                                    })
                            {
                                let page_id = self.active_page().id;
                                if let Some(tx) =
                                    arc_core::build_delete_stroke_tx(&self.doc, page_id, sid)
                                {
                                    let _ = self.history.execute(&mut self.doc, tx);
                                    self.spatial_dirty = true;
                                }
                            }
                        }
                    }
                }

                // Draw Canvas using cached SpatialIndex
                self.ensure_spatial_index();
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
                if let Some((_, spatial)) = &self.cached_spatial {
                    draw_page(
                        &target,
                        &self.doc.pages[page_idx],
                        spatial,
                        &self.catalog,
                        &mut self.texture_cache,
                        &overlay,
                    );
                }

                // Live floating ghost preview while dragging an asset from a library onto the canvas!
                if let (Some(payload), Some(p)) = (&self.palette_drag, pointer_pos) {
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    let ghost_rect = Rect::from_center_size(p, Vec2::splat(52.0));
                    painter.rect_stroke(
                        ghost_rect,
                        6.0,
                        Stroke::new(2.0, Color32::from_rgb(59, 130, 246)),
                        StrokeKind::Inside,
                    );
                    let ghost_label = match payload {
                        PaletteDragPayload::Icon { display_name, .. } => display_name.as_str(),
                        PaletteDragPayload::Boundary { kind } => kind.display_label(),
                    };
                    painter.text(
                        Pos2::new(p.x, ghost_rect.max.y + 4.0),
                        Align2::CENTER_TOP,
                        ghost_label,
                        FontId::proportional(12.0),
                        Color32::from_rgb(59, 130, 246),
                    );
                }

                // Live dimensions badge while resizing a box or node.
                if let Some(rs) = &self.resize_state
                    && let Some(node) = self.doc.pages[page_idx].nodes.get(&rs.node_id)
                {
                    let screen_br = self.camera.world_to_screen(
                        Point64::new(node.bounds.max_x(), node.bounds.max_y()),
                        origin,
                    );
                    painter.text(
                        Pos2::new(screen_br.x as f32 + 10.0, screen_br.y as f32 + 10.0),
                        Align2::LEFT_TOP,
                        format!("{:.0} × {:.0}", node.bounds.width, node.bounds.height),
                        FontId::proportional(12.0),
                        Color32::from_rgb(59, 130, 246),
                    );
                }

                if self.connect_source.is_some() {
                    painter.text(
                        rect.left_top() + Vec2::new(12.0, 12.0),
                        Align2::LEFT_TOP,
                        "Connect Mode: Click destination node...",
                        FontId::proportional(13.0),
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
