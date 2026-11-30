use arc_core::{GridConfig, Point64, Rect64};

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

/// Compute updated bounding box while dragging `handle` to `cursor_world`.
///
/// - Anchors the opposite edge(s) firmly so pulling West/North never drifts the East/South edges.
/// - Applies grid snapping to active edge(s) unless `alt_bypass` is true.
/// - Enforces `min_size = (min_w, min_h)` so the rectangle never collapses or inverts.
/// - Optionally preserves `initial` aspect ratio on corner drags when `keep_aspect` is true (`Shift`).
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
    let min_w = min_size.0.max(1.0);
    let min_h = min_size.1.max(1.0);

    let snap_scalar = |v: f64| -> f64 {
        if !alt_bypass && grid.snap_enabled && grid.spacing > 0.0 {
            (v / grid.spacing).round() * grid.spacing
        } else {
            v
        }
    };

    let mut min_x = initial.min_x();
    let mut max_x = initial.max_x();
    let mut min_y = initial.min_y();
    let mut max_y = initial.max_y();

    if handle.affects_west() {
        let target = snap_scalar(cursor_world.x);
        min_x = target.min(max_x - min_w);
    }
    if handle.affects_east() {
        let target = snap_scalar(cursor_world.x);
        max_x = target.max(min_x + min_w);
    }
    if handle.affects_north() {
        let target = snap_scalar(cursor_world.y);
        min_y = target.min(max_y - min_h);
    }
    if handle.affects_south() {
        let target = snap_scalar(cursor_world.y);
        max_y = target.max(min_y + min_h);
    }

    if keep_aspect && handle.is_corner() && initial.height > 1e-6 && initial.width > 1e-6 {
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

    Rect64::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

#[cfg(test)]
mod tests {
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

        // Pull East edge right -> West/North/South stay fixed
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

        // Pull West edge left -> East stays at 420.0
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

        // Pull North edge up -> South stays at 300.0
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

        // Pull South edge down -> North stays at 100.0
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
        let grid = GridConfig::default(); // 16.0 snap ON

        // Diagonal SouthEast pull snaps to nearest 16px grid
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

        // Pulling past opposite edge clamps cleanly to min_size without inverting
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

        // Shift aspect-ratio lock preserves 2:1 ratio on corner drag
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
    fn hit_test_finds_all_eight_handles() {
        let r = Rect64::new(100.0, 100.0, 300.0, 200.0);
        for handle in ResizeHandle::ALL {
            let p = handle.world_position(r);
            assert_eq!(hit_test_resize_handle(r, p, 8.0), Some(handle));
        }
        assert_eq!(hit_test_resize_handle(r, r.center(), 8.0), None);
    }
}
