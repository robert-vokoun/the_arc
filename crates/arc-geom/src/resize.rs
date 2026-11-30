use arc_core::{GridConfig, NodeId, Page, Point64, Rect64};

use crate::snap::{GuideLine, GuideOrientation, SnapResult};

/// Eight standard resize handles around a selected node or boundary box:
/// - 4 corners for simultaneous horizontal + vertical resizing
/// - 4 edge midpoints for single-axis horizontal or vertical resizing
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

impl ResizeHandle {
    pub const ALL: [Self; 8] = [
        Self::NorthWest,
        Self::North,
        Self::NorthEast,
        Self::East,
        Self::SouthEast,
        Self::South,
        Self::SouthWest,
        Self::West,
    ];

    #[must_use]
    pub const fn is_corner(self) -> bool {
        matches!(
            self,
            Self::NorthWest | Self::NorthEast | Self::SouthEast | Self::SouthWest
        )
    }

    #[must_use]
    pub const fn affects_west(self) -> bool {
        matches!(self, Self::NorthWest | Self::West | Self::SouthWest)
    }

    #[must_use]
    pub const fn affects_east(self) -> bool {
        matches!(self, Self::NorthEast | Self::East | Self::SouthEast)
    }

    #[must_use]
    pub const fn affects_north(self) -> bool {
        matches!(self, Self::NorthWest | Self::North | Self::NorthEast)
    }

    #[must_use]
    pub const fn affects_south(self) -> bool {
        matches!(self, Self::SouthWest | Self::South | Self::SouthEast)
    }

    /// World-space center of this handle for a given node bounding box.
    #[must_use]
    pub fn world_position(self, bounds: Rect64) -> Point64 {
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        match self {
            Self::NorthWest => Point64::new(bounds.min_x(), bounds.min_y()),
            Self::North => Point64::new(cx, bounds.min_y()),
            Self::NorthEast => Point64::new(bounds.max_x(), bounds.min_y()),
            Self::East => Point64::new(bounds.max_x(), cy),
            Self::SouthEast => Point64::new(bounds.max_x(), bounds.max_y()),
            Self::South => Point64::new(cx, bounds.max_y()),
            Self::SouthWest => Point64::new(bounds.min_x(), bounds.max_y()),
            Self::West => Point64::new(bounds.min_x(), cy),
        }
    }
}

/// Fine-grained snapping configuration for interactive resizing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizeSnapOptions {
    /// Quantization step in world units (`0.0` or `1.0` = smooth pixel control; `4.0`/`8.0`/`16.0` = stepped).
    pub snap_step: f64,
    pub smart_guides_enabled: bool,
    pub guide_threshold: f64,
    pub alt_bypass: bool,
    pub keep_aspect: bool,
}

impl Default for ResizeSnapOptions {
    fn default() -> Self {
        Self {
            snap_step: 1.0,
            smart_guides_enabled: true,
            guide_threshold: 5.0,
            alt_bypass: false,
            keep_aspect: false,
        }
    }
}

/// Hit-test all 8 resize handles for `bounds` in world space.
/// Corners are checked with priority so tiny boxes remain easy to resize diagonally.
#[must_use]
pub fn hit_test_resize_handle(
    bounds: Rect64,
    world_pt: Point64,
    tolerance: f64,
) -> Option<ResizeHandle> {
    let mut best: Option<(f64, ResizeHandle)> = None;
    for handle in ResizeHandle::ALL {
        let pos = handle.world_position(bounds);
        let dx = (world_pt.x - pos.x).abs();
        let dy = (world_pt.y - pos.y).abs();
        if dx <= tolerance && dy <= tolerance {
            let dist = dx.hypot(dy);
            let is_better = best.is_none_or(|(best_d, best_h)| {
                dist < best_d - 1e-6
                    || ((dist - best_d).abs() <= 1e-6 && handle.is_corner() && !best_h.is_corner())
            });
            if is_better {
                best = Some((dist, handle));
            }
        }
    }
    best.map(|(_, h)| h)
}

/// Smooth, grab-offset-compensated resize with magnetic smart-edge alignment guides and
/// configurable fine step granularity (`1px`, `4px`, `8px`, `16px`, or `Alt` sub-pixel).
#[must_use]
pub fn apply_resize_smooth(
    initial: Rect64,
    handle: ResizeHandle,
    effective_cursor: Point64,
    min_size: (f64, f64),
    page: &Page,
    resizing_id: NodeId,
    opts: ResizeSnapOptions,
) -> SnapResult {
    let min_w = min_size.0.max(1.0);
    let min_h = min_size.1.max(1.0);

    let snap_scalar = |v: f64| -> f64 {
        if !opts.alt_bypass && opts.snap_step > 0.0 {
            (v / opts.snap_step).round() * opts.snap_step
        } else {
            v
        }
    };

    let mut min_x = initial.min_x();
    let mut max_x = initial.max_x();
    let mut min_y = initial.min_y();
    let mut max_y = initial.max_y();
    let mut guides = Vec::new();

    // Check magnetic edge alignment guides first, falling back to smooth `snap_step` motion.
    if handle.affects_west() {
        let (target, guide) = snap_x_edge(
            effective_cursor.x,
            min_y,
            max_y,
            page,
            resizing_id,
            opts,
            &snap_scalar,
        );
        min_x = target.min(max_x - min_w);
        if let Some(g) = guide
            && (min_x - target).abs() < 1e-6
        {
            guides.push(g);
        }
    }
    if handle.affects_east() {
        let (target, guide) = snap_x_edge(
            effective_cursor.x,
            min_y,
            max_y,
            page,
            resizing_id,
            opts,
            &snap_scalar,
        );
        max_x = target.max(min_x + min_w);
        if let Some(g) = guide
            && (max_x - target).abs() < 1e-6
        {
            guides.push(g);
        }
    }
    if handle.affects_north() {
        let (target, guide) = snap_y_edge(
            effective_cursor.y,
            min_x,
            max_x,
            page,
            resizing_id,
            opts,
            &snap_scalar,
        );
        min_y = target.min(max_y - min_h);
        if let Some(g) = guide
            && (min_y - target).abs() < 1e-6
        {
            guides.push(g);
        }
    }
    if handle.affects_south() {
        let (target, guide) = snap_y_edge(
            effective_cursor.y,
            min_x,
            max_x,
            page,
            resizing_id,
            opts,
            &snap_scalar,
        );
        max_y = target.max(min_y + min_h);
        if let Some(g) = guide
            && (max_y - target).abs() < 1e-6
        {
            guides.push(g);
        }
    }

    if opts.keep_aspect && handle.is_corner() && initial.height > 1e-6 && initial.width > 1e-6 {
        let aspect = initial.width / initial.height;
        let cur_w = (max_x - min_x).max(min_w);
        let cur_h = (max_y - min_y).max(min_h);
        let scale_w = cur_w / initial.width;
        let scale_h = cur_h / initial.height;
        let (final_w, final_h) = if scale_w >= scale_h {
            let h = (cur_w / aspect).max(min_h);
            (h * aspect, h)
        } else {
            let w = (cur_h * aspect).max(min_w);
            (w, w / aspect)
        };

        if handle.affects_west() {
            min_x = max_x - final_w;
        } else {
            max_x = min_x + final_w;
        }
        if handle.affects_north() {
            min_y = max_y - final_h;
        } else {
            max_y = min_y + final_h;
        }
    }

    SnapResult {
        bounds: Rect64::new(min_x, min_y, max_x - min_x, max_y - min_y),
        guides,
    }
}

/// Stateless helper retained for direct grid-based resize calculations and unit tests.
#[must_use]
pub fn apply_resize(
    initial: Rect64,
    handle: ResizeHandle,
    cursor_world: Point64,
    min_size: (f64, f64),
    grid: GridConfig,
    alt_bypass: bool,
    keep_aspect: bool,
) -> Rect64 {
    let dummy_page = Page::new("stateless");
    let step = if grid.snap_enabled { grid.spacing } else { 0.0 };
    apply_resize_smooth(
        initial,
        handle,
        cursor_world,
        min_size,
        &dummy_page,
        NodeId::from_u128(0),
        ResizeSnapOptions {
            snap_step: step,
            smart_guides_enabled: false,
            guide_threshold: 0.0,
            alt_bypass,
            keep_aspect,
        },
    )
    .bounds
}

fn snap_x_edge(
    raw_x: f64,
    span_min_y: f64,
    span_max_y: f64,
    page: &Page,
    resizing_id: NodeId,
    opts: ResizeSnapOptions,
    fallback_snap: &dyn Fn(f64) -> f64,
) -> (f64, Option<GuideLine>) {
    if !opts.alt_bypass && opts.smart_guides_enabled && opts.guide_threshold > 0.0 {
        let mut best_dist = opts.guide_threshold + 1.0;
        let mut best_match: Option<(f64, GuideLine)> = None;
        for other in page.nodes.values() {
            if other.id == resizing_id {
                continue;
            }
            for ox in [
                other.bounds.min_x(),
                other.bounds.center().x,
                other.bounds.max_x(),
            ] {
                let d = (raw_x - ox).abs();
                if d <= opts.guide_threshold && d < best_dist {
                    best_dist = d;
                    best_match = Some((
                        ox,
                        GuideLine {
                            orientation: GuideOrientation::Vertical,
                            coordinate: ox,
                            span_start: span_min_y.min(other.bounds.min_y()),
                            span_end: span_max_y.max(other.bounds.max_y()),
                        },
                    ));
                }
            }
        }
        if let Some((ox, guide)) = best_match {
            return (ox, Some(guide));
        }
    }
    (fallback_snap(raw_x), None)
}

fn snap_y_edge(
    raw_y: f64,
    span_min_x: f64,
    span_max_x: f64,
    page: &Page,
    resizing_id: NodeId,
    opts: ResizeSnapOptions,
    fallback_snap: &dyn Fn(f64) -> f64,
) -> (f64, Option<GuideLine>) {
    if !opts.alt_bypass && opts.smart_guides_enabled && opts.guide_threshold > 0.0 {
        let mut best_dist = opts.guide_threshold + 1.0;
        let mut best_match: Option<(f64, GuideLine)> = None;
        for other in page.nodes.values() {
            if other.id == resizing_id {
                continue;
            }
            for oy in [
                other.bounds.min_y(),
                other.bounds.center().y,
                other.bounds.max_y(),
            ] {
                let d = (raw_y - oy).abs();
                if d <= opts.guide_threshold && d < best_dist {
                    best_dist = d;
                    best_match = Some((
                        oy,
                        GuideLine {
                            orientation: GuideOrientation::Horizontal,
                            coordinate: oy,
                            span_start: span_min_x.min(other.bounds.min_x()),
                            span_end: span_max_x.max(other.bounds.max_x()),
                        },
                    ));
                }
            }
        }
        if let Some((oy, guide)) = best_match {
            return (oy, Some(guide));
        }
    }
    (fallback_snap(raw_y), None)
}

#[cfg(test)]
mod tests {
    use arc_core::{BoundaryKind, LayerKind, Node};

    use super::*;

    #[test]
    fn horizontal_and_vertical_edge_resizes_anchor_opposite_sides() {
        let initial = Rect64::new(100.0, 100.0, 320.0, 200.0);
        let grid = GridConfig {
            spacing: 16.0,
            visible: true,
            snap_enabled: false,
            smart_guides_enabled: false,
        };

        let east = apply_resize(
            initial,
            ResizeHandle::East,
            Point64::new(500.0, 150.0),
            (120.0, 80.0),
            grid,
            false,
            false,
        );
        assert_eq!(east, Rect64::new(100.0, 100.0, 400.0, 200.0));

        let west = apply_resize(
            initial,
            ResizeHandle::West,
            Point64::new(60.0, 150.0),
            (120.0, 80.0),
            grid,
            false,
            false,
        );
        assert_eq!(west, Rect64::new(60.0, 100.0, 360.0, 200.0));

        let north = apply_resize(
            initial,
            ResizeHandle::North,
            Point64::new(200.0, 40.0),
            (120.0, 80.0),
            grid,
            false,
            false,
        );
        assert_eq!(north, Rect64::new(100.0, 40.0, 320.0, 260.0));

        let south = apply_resize(
            initial,
            ResizeHandle::South,
            Point64::new(200.0, 380.0),
            (120.0, 80.0),
            grid,
            false,
            false,
        );
        assert_eq!(south, Rect64::new(100.0, 100.0, 320.0, 280.0));
    }

    #[test]
    fn corner_resize_snaps_clamps_min_and_supports_aspect_lock() {
        let initial = Rect64::new(64.0, 64.0, 256.0, 128.0);
        let grid = GridConfig::default();

        let se = apply_resize(
            initial,
            ResizeHandle::SouthEast,
            Point64::new(402.0, 270.0),
            (120.0, 80.0),
            grid,
            false,
            false,
        );
        assert_eq!(se, Rect64::new(64.0, 64.0, 336.0, 208.0));

        let clamped = apply_resize(
            initial,
            ResizeHandle::NorthWest,
            Point64::new(999.0, 999.0),
            (120.0, 80.0),
            grid,
            true,
            false,
        );
        assert!((clamped.width - 120.0).abs() < 1e-6);
        assert!((clamped.height - 80.0).abs() < 1e-6);
        assert!((clamped.max_x() - initial.max_x()).abs() < 1e-6);
        assert!((clamped.max_y() - initial.max_y()).abs() < 1e-6);

        let locked = apply_resize(
            initial,
            ResizeHandle::SouthEast,
            Point64::new(464.0, 214.0),
            (64.0, 32.0),
            grid,
            true,
            true,
        );
        assert!(((locked.width / locked.height) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn smooth_resize_has_1px_granularity_and_magnetic_edge_guides() {
        let mut page = Page::new("Smooth");
        let layer = page.default_layer_id(LayerKind::Architecture);
        let neighbor = Node::new_boundary(
            layer,
            BoundaryKind::Subnet,
            "snet-a",
            Rect64::new(100.0, 400.0, 317.0, 140.0), // right edge = 417.0
        );
        page.nodes.insert(neighbor.id, neighbor);

        let vnet = Node::new_boundary(
            layer,
            BoundaryKind::VirtualNetwork,
            "vnet-a",
            Rect64::new(100.0, 100.0, 300.0, 200.0),
        );
        let vnet_id = vnet.id;
        let vnet_init = vnet.bounds;
        page.nodes.insert(vnet_id, vnet);

        // Moving 1.2px outside magnetic guide moves smoothly by 1px (to 401.0), NOT jumping 16px!
        let r1 = apply_resize_smooth(
            vnet_init,
            ResizeHandle::East,
            Point64::new(401.2, 200.0),
            (120.0, 80.0),
            &page,
            vnet_id,
            ResizeSnapOptions::default(),
        );
        assert!((r1.bounds.max_x() - 401.0).abs() < 1e-6);
        assert!(r1.guides.is_empty());

        // Approaching 417.0 within 5px magnetically aligns to neighbor's 417.0 right edge!
        let r2 = apply_resize_smooth(
            vnet_init,
            ResizeHandle::East,
            Point64::new(415.4, 200.0),
            (120.0, 80.0),
            &page,
            vnet_id,
            ResizeSnapOptions::default(),
        );
        assert!((r2.bounds.max_x() - 417.0).abs() < 1e-6);
        assert_eq!(r2.guides.len(), 1);
    }

    #[test]
    fn hit_test_finds_all_eight_handles() {
        let r = Rect64::new(100.0, 100.0, 300.0, 200.0);
        for handle in ResizeHandle::ALL {
            let p = handle.world_position(r);
            assert_eq!(hit_test_resize_handle(r, p, 8.0), Some(handle));
        }
        assert_eq!(hit_test_resize_handle(r, r.center(), 8.0), None);
    }
}
