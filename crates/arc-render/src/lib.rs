//! `arc-render` — `egui 0.37` single-rect batched canvas renderer with `rstar` frustum culling,
//! lazy quantized `resvg` texture caching, HiDPI fractional scaling, smart alignment guides,
//! and variable-width freehand stroke rendering.

use std::collections::{HashMap, HashSet};

use arc_assets::IconCatalog;
use arc_core::{
    CanvasBackground, ColorRgba, IconRef, LayerId, NodeId, Page, Point64, Rect64, StrokeId,
};
use arc_geom::{Camera, GuideLine, GuideOrientation, ResizeHandle, SpatialIndex};
use egui::{
    Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};

const BUCKETS: [u32; 5] = [32, 64, 128, 256, 512];
const MAX_RASTER_PER_FRAME: usize = 6;

/// Quantized lazy SVG texture cache backed by `resvg` + `tiny-skia`.
#[derive(Default)]
pub struct IconTextureCache {
    textures: HashMap<(IconRef, u32), TextureHandle>,
    rasterized_this_frame: usize,
}

impl IconTextureCache {
    pub fn begin_frame(&mut self) {
        self.rasterized_this_frame = 0;
    }

    #[must_use]
    pub fn quantize_bucket(physical_px: f32) -> u32 {
        for b in BUCKETS {
            if physical_px <= b as f32 {
                return b;
            }
        }
        512
    }

    /// Fetch (or lazily rasterize within frame budget) a crisp texture for `icon_ref` at `bucket`.
    /// Falls back to the nearest already-cached bucket while zooming to prevent frame hitches.
    pub fn get_or_rasterize(
        &mut self,
        ctx: &egui::Context,
        catalog: &IconCatalog,
        icon_ref: &IconRef,
        desired_physical_px: f32,
    ) -> Option<&TextureHandle> {
        let bucket = Self::quantize_bucket(desired_physical_px);
        let key = (icon_ref.clone(), bucket);

        if !self.textures.contains_key(&key)
            && self.rasterized_this_frame < MAX_RASTER_PER_FRAME
            && let Some(entry) = catalog.get(icon_ref)
            && let Some(img) = rasterize_svg_premultiplied(&entry.svg, bucket)
        {
            let tex_name = format!("arc_icon_{}_{}_{}", icon_ref.pack_id, icon_ref.slug, bucket);
            let handle = ctx.load_texture(tex_name, img, TextureOptions::LINEAR);
            self.textures.insert(key.clone(), handle);
            self.rasterized_this_frame += 1;
        }

        if self.textures.contains_key(&key) {
            return self.textures.get(&key);
        }

        // Fallback to any already-cached bucket for this icon during smooth zoom.
        for &b in BUCKETS.iter().rev() {
            let fallback_key = (icon_ref.clone(), b);
            if self.textures.contains_key(&fallback_key) {
                return self.textures.get(&fallback_key);
            }
        }
        None
    }
}

fn rasterize_svg_premultiplied(svg: &str, size: u32) -> Option<ColorImage> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let svg_size = tree.size();
    let scale_x = size as f32 / svg_size.width().max(1.0);
    let scale_y = size as f32 / svg_size.height().max(1.0);
    let scale = scale_x.min(scale_y);
    let offset_x = (size as f32 - svg_size.width() * scale) * 0.5;
    let offset_y = (size as f32 - svg_size.height() * scale) * 0.5;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let transform =
        resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(offset_x, offset_y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Direct sRGB premultiplied RGBA handoff — zero unmultiply overhead and no dark halo fringes!
    Some(ColorImage::from_rgba_premultiplied(
        [size as usize, size as usize],
        pixmap.data(),
    ))
}

pub struct RenderTarget<'a> {
    pub ctx: &'a egui::Context,
    pub painter: &'a Painter,
    pub canvas_rect: Rect,
    pub camera: Camera,
}

pub struct RenderOverlay<'a> {
    pub selected_nodes: &'a HashSet<NodeId>,
    pub selected_strokes: &'a HashSet<StrokeId>,
    pub active_guides: &'a [GuideLine],
    pub drop_target_boundary: Option<NodeId>,
    pub active_resize_handle: Option<ResizeHandle>,
    pub live_stroke_outline: &'a [Point64],
    pub live_stroke_color: ColorRgba,
    pub background: CanvasBackground,
}

/// Render an entire diagram page inside `target.canvas_rect` using frustum culling and batched painter calls.
pub fn draw_page(
    target: &RenderTarget<'_>,
    page: &Page,
    spatial: &SpatialIndex,
    catalog: &IconCatalog,
    cache: &mut IconTextureCache,
    overlay: &RenderOverlay<'_>,
) {
    let ctx = target.ctx;
    let painter = target.painter;
    let canvas_rect = target.canvas_rect;
    let camera = target.camera;
    let origin = Point64::new(f64::from(canvas_rect.min.x), f64::from(canvas_rect.min.y));
    let viewport_size = Point64::new(
        f64::from(canvas_rect.width()),
        f64::from(canvas_rect.height()),
    );
    let visible_world = camera.visible_world_rect(viewport_size);
    let ppp = ctx.pixels_per_point();

    // 1. Canvas Background
    let bg_color = match overlay.background {
        CanvasBackground::Light => Color32::from_rgb(248, 250, 252),
        CanvasBackground::Dark => Color32::from_rgb(15, 23, 42),
        CanvasBackground::Transparent => Color32::from_rgb(30, 41, 59),
    };
    painter.rect_filled(canvas_rect, 0.0, bg_color);

    // 2. Grid Overlay
    if page.grid.visible && page.grid.spacing * camera.zoom >= 6.0 {
        draw_grid(
            painter,
            canvas_rect,
            origin,
            visible_world,
            camera,
            page.grid.spacing,
            overlay.background,
        );
    }

    // 3. Optional Page / Print Boundary Guide
    if let Some(guide) = page.page_guide {
        let (pw, ph) = guide.dimensions();
        let screen_r =
            to_egui_rect(camera.world_rect_to_screen(Rect64::new(0.0, 0.0, pw, ph), origin));
        let guide_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(100, 116, 139, 120));
        painter.rect_stroke(screen_r, 0.0, guide_stroke, StrokeKind::Inside);
    }

    // 4. Frustum-Culled Visible Nodes
    let visible_ids = spatial.visible_nodes(visible_world);
    let mut boundaries = Vec::new();
    let mut leaves = Vec::new();
    for id in visible_ids {
        if let Some(node) = page.nodes.get(&id) {
            if !is_layer_visible(page, node.layer_id) {
                continue;
            }
            if node.kind.is_boundary() {
                boundaries.push(node);
            } else {
                leaves.push(node);
            }
        }
    }
    boundaries.sort_by(|a, b| b.bounds.area().total_cmp(&a.bounds.area()));
    leaves.sort_by_key(|n| n.z_index);

    let label_color = match overlay.background {
        CanvasBackground::Light => Color32::from_rgb(15, 23, 42),
        CanvasBackground::Dark | CanvasBackground::Transparent => Color32::from_rgb(241, 245, 249),
    };

    // 5. Render Boundaries
    for node in boundaries {
        let rect = to_egui_rect(camera.world_rect_to_screen(node.bounds, origin));
        let is_selected = overlay.selected_nodes.contains(&node.id);
        let is_drop_target = overlay.drop_target_boundary == Some(node.id);
        let stroke_col = if is_drop_target {
            Color32::from_rgb(16, 185, 129)
        } else if is_selected {
            Color32::from_rgb(59, 130, 246)
        } else {
            to_color32(node.style.stroke)
        };
        let stroke_w = if is_drop_target || is_selected {
            2.5
        } else {
            node.style.stroke_width
        };
        painter.rect_filled(
            rect,
            node.style.corner_radius * camera.zoom as f32,
            to_color32(node.style.fill),
        );
        painter.rect_stroke(
            rect,
            node.style.corner_radius * camera.zoom as f32,
            Stroke::new(stroke_w, stroke_col),
            StrokeKind::Inside,
        );
        let header_pos = Pos2::new(rect.min.x + 8.0, rect.min.y + 6.0);
        let header_text = if let Some(cidr) = node.semantic.as_ref().and_then(|m| m.cidr.as_deref())
        {
            format!("{} ({cidr})", node.label)
        } else {
            node.label.clone()
        };
        painter.text(
            header_pos,
            Align2::LEFT_TOP,
            header_text,
            FontId::proportional((12.0 * camera.zoom as f32).clamp(9.0, 22.0)),
            stroke_col,
        );
    }

    // 6. Render Connectors
    for conn in page.connectors.values() {
        if !is_layer_visible(page, conn.layer_id) || conn.waypoints.len() < 2 {
            continue;
        }
        let pts: Vec<Pos2> = conn
            .waypoints
            .iter()
            .map(|p| to_pos2(camera.world_to_screen(*p, origin)))
            .collect();
        let stroke = Stroke::new(
            (conn.stroke_width * camera.zoom as f32).max(1.0),
            to_color32(conn.color),
        );
        painter.add(Shape::line(pts.clone(), stroke));
        if conn.arrow_end && pts.len() >= 2 {
            let a = pts[pts.len() - 2];
            let b = pts[pts.len() - 1];
            draw_arrowhead(
                painter,
                a,
                b,
                to_color32(conn.color),
                (9.0 * camera.zoom as f32).clamp(5.0, 14.0),
            );
        }
        if let Some(label) = &conn.label {
            let mid = pts[pts.len() / 2];
            painter.text(
                mid + Vec2::new(0.0, -8.0),
                Align2::CENTER_BOTTOM,
                label,
                FontId::proportional((11.0 * camera.zoom as f32).clamp(8.0, 18.0)),
                label_color,
            );
        }
    }

    // 7. Render Leaf / Icon Nodes
    for node in leaves {
        let rect = to_egui_rect(camera.world_rect_to_screen(node.bounds, origin));
        let is_selected = overlay.selected_nodes.contains(&node.id);
        let physical_px = rect.width().max(rect.height()) * ppp;

        let mut drew_svg = false;
        if let Some(iref) = &node.icon_ref
            && let Some(tex) = cache.get_or_rasterize(ctx, catalog, iref, physical_px)
        {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            drew_svg = true;
        }

        if !drew_svg {
            // Graceful vector placeholder when an imported diagram references an uninstalled pack.
            painter.rect_filled(rect, 6.0, to_color32(node.style.fill));
            painter.rect_stroke(
                rect,
                6.0,
                Stroke::new(1.5, to_color32(node.style.stroke)),
                StrokeKind::Inside,
            );
        }

        if is_selected && overlay.selected_nodes.len() > 1 {
            painter.rect_stroke(
                rect.expand(2.0),
                4.0,
                Stroke::new(2.0, Color32::from_rgb(59, 130, 246)),
                StrokeKind::Outside,
            );
        }

        painter.text(
            Pos2::new(rect.center().x, rect.max.y + 4.0),
            Align2::CENTER_TOP,
            &node.label,
            FontId::proportional((12.0 * camera.zoom as f32).clamp(9.0, 20.0)),
            label_color,
        );
    }

    // 8. Render Freehand Sketch Strokes
    for sid in spatial.visible_strokes(visible_world) {
        if let Some(stroke) = page.strokes.get(&sid) {
            if !is_layer_visible(page, stroke.layer_id) || stroke.outline.len() < 3 {
                continue;
            }
            let pts: Vec<Pos2> = stroke
                .outline
                .iter()
                .map(|p| to_pos2(camera.world_to_screen(*p, origin)))
                .collect();
            let fill = to_color32(stroke.color);
            let border = if overlay.selected_strokes.contains(&sid) {
                Stroke::new(1.5, Color32::from_rgb(59, 130, 246))
            } else {
                Stroke::NONE
            };
            painter.add(Shape::convex_polygon(pts, fill, border));
        }
    }

    // Live stroke preview while drawing
    if overlay.live_stroke_outline.len() >= 3 {
        let pts: Vec<Pos2> = overlay
            .live_stroke_outline
            .iter()
            .map(|p| to_pos2(camera.world_to_screen(*p, origin)))
            .collect();
        painter.add(Shape::convex_polygon(
            pts,
            to_color32(overlay.live_stroke_color),
            Stroke::NONE,
        ));
    }

    // 9. Smart Alignment Guide Lines
    let guide_stroke = Stroke::new(1.0, Color32::from_rgb(236, 72, 153));
    for g in overlay.active_guides {
        let (a, b) = match g.orientation {
            GuideOrientation::Vertical => (
                camera.world_to_screen(Point64::new(g.coordinate, g.span_start), origin),
                camera.world_to_screen(Point64::new(g.coordinate, g.span_end), origin),
            ),
            GuideOrientation::Horizontal => (
                camera.world_to_screen(Point64::new(g.span_start, g.coordinate), origin),
                camera.world_to_screen(Point64::new(g.span_end, g.coordinate), origin),
            ),
        };
        painter.line_segment([to_pos2(a), to_pos2(b)], guide_stroke);
    }

    // 10. Top-Most 8-Handle Resize Overlay (Corners + Horizontal/Vertical Edge Midpoints)
    if overlay.selected_nodes.len() == 1
        && let Some(&sel_id) = overlay.selected_nodes.iter().next()
        && let Some(node) = page.nodes.get(&sel_id)
    {
        let sel_rect = to_egui_rect(camera.world_rect_to_screen(node.bounds, origin));
        painter.rect_stroke(
            sel_rect,
            0.0,
            Stroke::new(1.5, Color32::from_rgb(59, 130, 246)),
            StrokeKind::Outside,
        );

        let handle_half = 4.5_f32;
        for handle in ResizeHandle::ALL {
            let center =
                to_pos2(camera.world_to_screen(handle.world_position(node.bounds), origin));
            let hrect = Rect::from_center_size(center, Vec2::splat(handle_half * 2.0));
            let highlighted = overlay.active_resize_handle == Some(handle);
            let (fill, stroke) = if highlighted {
                (
                    Color32::from_rgb(59, 130, 246),
                    Stroke::new(1.5, Color32::WHITE),
                )
            } else {
                (
                    Color32::WHITE,
                    Stroke::new(1.5, Color32::from_rgb(59, 130, 246)),
                )
            };
            painter.rect_filled(hrect, 1.5, fill);
            painter.rect_stroke(hrect, 1.5, stroke, StrokeKind::Inside);
        }
    }
}

fn draw_grid(
    painter: &Painter,
    canvas_rect: Rect,
    origin: Point64,
    visible_world: Rect64,
    camera: Camera,
    spacing: f64,
    background: CanvasBackground,
) {
    let dot_color = match background {
        CanvasBackground::Light => Color32::from_rgba_unmultiplied(148, 163, 184, 90),
        CanvasBackground::Dark | CanvasBackground::Transparent => {
            Color32::from_rgba_unmultiplied(148, 163, 184, 45)
        }
    };
    let start_x = (visible_world.min_x() / spacing).floor() * spacing;
    let start_y = (visible_world.min_y() / spacing).floor() * spacing;
    let mut x = start_x;
    while x <= visible_world.max_x() {
        let sx = camera.world_to_screen(Point64::new(x, 0.0), origin).x as f32;
        painter.line_segment(
            [
                Pos2::new(sx, canvas_rect.min.y),
                Pos2::new(sx, canvas_rect.max.y),
            ],
            Stroke::new(0.5, dot_color),
        );
        x += spacing;
    }
    let mut y = start_y;
    while y <= visible_world.max_y() {
        let sy = camera.world_to_screen(Point64::new(0.0, y), origin).y as f32;
        painter.line_segment(
            [
                Pos2::new(canvas_rect.min.x, sy),
                Pos2::new(canvas_rect.max.x, sy),
            ],
            Stroke::new(0.5, dot_color),
        );
        y += spacing;
    }
}

fn draw_arrowhead(painter: &Painter, from: Pos2, to: Pos2, color: Color32, size: f32) {
    let dir = (to - from).normalized();
    if dir.length_sq() < 0.01 {
        return;
    }
    let perp = Vec2::new(-dir.y, dir.x);
    let left = to - dir * size + perp * (size * 0.45);
    let right = to - dir * size - perp * (size * 0.45);
    painter.add(Shape::convex_polygon(
        vec![to, left, right],
        color,
        Stroke::NONE,
    ));
}

fn is_layer_visible(page: &Page, layer_id: LayerId) -> bool {
    page.layers
        .iter()
        .find(|l| l.id == layer_id)
        .is_none_or(|l| l.visible)
}

fn to_color32(c: ColorRgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

fn to_pos2(p: Point64) -> Pos2 {
    Pos2::new(p.x as f32, p.y as f32)
}

fn to_egui_rect(r: Rect64) -> Rect {
    Rect::from_min_size(
        Pos2::new(r.x as f32, r.y as f32),
        Vec2::new(r.width as f32, r.height as f32),
    )
}
