use arc_core::{GridConfig, NodeId, Page, Point64, Rect64};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideLine {
    pub orientation: GuideOrientation,
    /// X coordinate for `Vertical`, Y coordinate for `Horizontal`.
    pub coordinate: f64,
    pub span_start: f64,
    pub span_end: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapResult {
    pub bounds: Rect64,
    pub guides: Vec<GuideLine>,
}

#[must_use]
pub fn snap_point_to_grid(p: Point64, grid: GridConfig, alt_bypass: bool) -> Point64 {
    if alt_bypass || !grid.snap_enabled || grid.spacing <= 0.0 {
        return p;
    }
    Point64::new(
        (p.x / grid.spacing).round() * grid.spacing,
        (p.y / grid.spacing).round() * grid.spacing,
    )
}

/// Snap a dragged node's bounding box against smart object alignment guides and the grid.
/// Holding `alt_bypass = true` disables all snapping immediately.
#[must_use]
pub fn snap_bounds(
    candidate: Rect64,
    page: &Page,
    moving_ids: &[NodeId],
    snap_threshold: f64,
    alt_bypass: bool,
) -> SnapResult {
    if alt_bypass {
        return SnapResult {
            bounds: candidate,
            guides: Vec::new(),
        };
    }

    let mut snapped = candidate;
    let mut guides = Vec::new();
    let mut snapped_x = false;
    let mut snapped_y = false;

    if page.grid.smart_guides_enabled {
        let cand_xs = [candidate.min_x(), candidate.center().x, candidate.max_x()];
        let cand_ys = [candidate.min_y(), candidate.center().y, candidate.max_y()];

        let mut best_dx = snap_threshold + 1.0;
        let mut best_x_guide: Option<GuideLine> = None;

        let mut best_dy = snap_threshold + 1.0;
        let mut best_y_guide: Option<GuideLine> = None;

        for other in page.nodes.values() {
            if moving_ids.contains(&other.id) {
                continue;
            }
            let other_xs = [
                other.bounds.min_x(),
                other.bounds.center().x,
                other.bounds.max_x(),
            ];
            for cx in cand_xs {
                for ox in other_xs {
                    let delta = ox - cx;
                    if delta.abs() < best_dx.abs() && delta.abs() <= snap_threshold {
                        best_dx = delta;
                        best_x_guide = Some(GuideLine {
                            orientation: GuideOrientation::Vertical,
                            coordinate: ox,
                            span_start: candidate.min_y().min(other.bounds.min_y()),
                            span_end: candidate.max_y().max(other.bounds.max_y()),
                        });
                    }
                }
            }

            let other_ys = [
                other.bounds.min_y(),
                other.bounds.center().y,
                other.bounds.max_y(),
            ];
            for cy in cand_ys {
                for oy in other_ys {
                    let delta = oy - cy;
                    if delta.abs() < best_dy.abs() && delta.abs() <= snap_threshold {
                        best_dy = delta;
                        best_y_guide = Some(GuideLine {
                            orientation: GuideOrientation::Horizontal,
                            coordinate: oy,
                            span_start: candidate.min_x().min(other.bounds.min_x()),
                            span_end: candidate.max_x().max(other.bounds.max_x()),
                        });
                    }
                }
            }
        }

        if let Some(gx) = best_x_guide {
            snapped.x += best_dx;
            guides.push(gx);
            snapped_x = true;
        }
        if let Some(gy) = best_y_guide {
            snapped.y += best_dy;
            guides.push(gy);
            snapped_y = true;
        }
    }

    if page.grid.snap_enabled && page.grid.spacing > 0.0 {
        let s = page.grid.spacing;
        if !snapped_x {
            snapped.x = (snapped.x / s).round() * s;
        }
        if !snapped_y {
            snapped.y = (snapped.y / s).round() * s;
        }
    }

    SnapResult {
        bounds: snapped,
        guides,
    }
}

#[cfg(test)]
mod tests {
    use arc_core::{IconRef, LayerKind, Node};

    use super::*;

    #[test]
    fn smart_guide_snaps_center_and_alt_bypasses() {
        let mut page = Page::new("Test");
        let layer = page.default_layer_id(LayerKind::Architecture);
        let anchor = Node::new_icon(
            layer,
            "SQL",
            IconRef::new("azure-public", "sql-database"),
            Rect64::new(100.0, 100.0, 64.0, 64.0),
        );
        page.nodes.insert(anchor.id, anchor);

        let dragged = Rect64::new(103.0, 220.0, 64.0, 64.0);
        let res = snap_bounds(dragged, &page, &[], 6.0, false);
        assert!((res.bounds.x - 100.0).abs() < 1e-6);
        assert_eq!(res.guides.len(), 1);

        let bypassed = snap_bounds(dragged, &page, &[], 6.0, true);
        assert_eq!(bypassed.bounds, dragged);
        assert!(bypassed.guides.is_empty());
    }
}
