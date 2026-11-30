use arc_core::{EdgeId, NodeId, Page, Point64, Rect64, StrokeId};
use rstar::{AABB, RTree, RTreeObject};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexedItem {
    Node(NodeId),
    Stroke(StrokeId),
}

#[derive(Debug, Clone, Copy)]
struct SpatialEntry {
    item: IndexedItem,
    aabb: AABB<[f64; 2]>,
}

impl RTreeObject for SpatialEntry {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.aabb
    }
}

/// Hit-test result ordered by priority: ports -> strokes -> connectors -> leaf nodes -> boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    Port { node_id: NodeId, port_id: String },
    Stroke(StrokeId),
    Connector(EdgeId),
    Node(NodeId),
}

/// R*-tree backed spatial index for fast frustum culling, hit-testing, and marquee selection.
#[derive(Debug, Default)]
pub struct SpatialIndex {
    tree: RTree<SpatialEntry>,
}

impl SpatialIndex {
    #[must_use]
    pub fn build(page: &Page) -> Self {
        let mut entries = Vec::with_capacity(page.nodes.len() + page.strokes.len());
        for node in page.nodes.values() {
            entries.push(SpatialEntry {
                item: IndexedItem::Node(node.id),
                aabb: rect_to_aabb(node.bounds),
            });
        }
        for stroke in page.strokes.values() {
            if let Some(bounds) = points_bounds(&stroke.outline) {
                entries.push(SpatialEntry {
                    item: IndexedItem::Stroke(stroke.id),
                    aabb: rect_to_aabb(bounds.inflate(f64::from(stroke.base_width) + 4.0)),
                });
            }
        }
        Self {
            tree: RTree::bulk_load(entries),
        }
    }

    #[must_use]
    pub fn visible_nodes(&self, viewport_world: Rect64) -> Vec<NodeId> {
        let env = rect_to_aabb(viewport_world);
        self.tree
            .locate_in_envelope_intersecting(&env)
            .filter_map(|e| match e.item {
                IndexedItem::Node(id) => Some(id),
                IndexedItem::Stroke(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn visible_strokes(&self, viewport_world: Rect64) -> Vec<StrokeId> {
        let env = rect_to_aabb(viewport_world);
        self.tree
            .locate_in_envelope_intersecting(&env)
            .filter_map(|e| match e.item {
                IndexedItem::Stroke(id) => Some(id),
                IndexedItem::Node(_) => None,
            })
            .collect()
    }

    /// Prioritized hit test in world space.
    #[must_use]
    pub fn hit_test(&self, page: &Page, world_pt: Point64, tolerance: f64) -> Option<HitTarget> {
        let query = rect_to_aabb(Rect64::new(
            world_pt.x - tolerance,
            world_pt.y - tolerance,
            tolerance * 2.0,
            tolerance * 2.0,
        ));

        let mut candidate_nodes = Vec::new();
        let mut candidate_strokes = Vec::new();
        for entry in self.tree.locate_in_envelope_intersecting(&query) {
            match entry.item {
                IndexedItem::Node(id) => candidate_nodes.push(id),
                IndexedItem::Stroke(id) => candidate_strokes.push(id),
            }
        }

        // 1. Magnetic Ports
        for &nid in &candidate_nodes {
            if let Some(node) = page.nodes.get(&nid) {
                for port in &node.ports {
                    if port.world_position(node.bounds).distance(world_pt) <= tolerance {
                        return Some(HitTarget::Port {
                            node_id: nid,
                            port_id: port.id.clone(),
                        });
                    }
                }
            }
        }

        // 2. Freehand Strokes (only on visible layers)
        for &sid in &candidate_strokes {
            if let Some(stroke) = page.strokes.get(&sid) {
                if !is_layer_visible(page, stroke.layer_id) {
                    continue;
                }
                let hit_dist = f64::from(stroke.base_width).max(tolerance);
                if polyline_distance(&stroke.outline, world_pt) <= hit_dist {
                    return Some(HitTarget::Stroke(sid));
                }
            }
        }

        // 3. Connectors
        for conn in page.connectors.values() {
            if !is_layer_visible(page, conn.layer_id) {
                continue;
            }
            if conn.waypoints.len() >= 2
                && polyline_distance(&conn.waypoints, world_pt) <= tolerance
            {
                return Some(HitTarget::Connector(conn.id));
            }
        }

        // 4. Leaf Nodes (highest z-index first), then Boundaries (smallest area / deepest first)
        let mut leaf_hits: Vec<_> = candidate_nodes
            .iter()
            .filter_map(|id| page.nodes.get(id))
            .filter(|n| {
                is_layer_visible(page, n.layer_id)
                    && !n.kind.is_boundary()
                    && n.bounds.contains_point(world_pt)
            })
            .collect();
        leaf_hits.sort_by_key(|n| std::cmp::Reverse(n.z_index));
        if let Some(top) = leaf_hits.first() {
            return Some(HitTarget::Node(top.id));
        }

        let mut boundary_hits: Vec<_> = candidate_nodes
            .iter()
            .filter_map(|id| page.nodes.get(id))
            .filter(|n| {
                is_layer_visible(page, n.layer_id)
                    && n.kind.is_boundary()
                    && n.bounds.contains_point(world_pt)
            })
            .collect();
        boundary_hits.sort_by(|a, b| a.bounds.area().total_cmp(&b.bounds.area()));
        boundary_hits.first().map(|b| HitTarget::Node(b.id))
    }

    /// Find the deepest compatible boundary box containing `center` (excluding `ignore_id`).
    #[must_use]
    pub fn deepest_boundary_at(
        &self,
        page: &Page,
        center: Point64,
        ignore_id: NodeId,
    ) -> Option<NodeId> {
        let query = rect_to_aabb(Rect64::new(center.x, center.y, 0.0, 0.0));
        let mut hits: Vec<_> = self
            .tree
            .locate_in_envelope_intersecting(&query)
            .filter_map(|e| match e.item {
                IndexedItem::Node(id) if id != ignore_id => page.nodes.get(&id),
                _ => None,
            })
            .filter(|n| n.kind.is_boundary() && n.bounds.contains_point(center))
            .collect();
        hits.sort_by(|a, b| a.bounds.area().total_cmp(&b.bounds.area()));
        hits.first().map(|n| n.id)
    }
}

fn is_layer_visible(page: &Page, layer_id: arc_core::LayerId) -> bool {
    page.layers
        .iter()
        .find(|l| l.id == layer_id)
        .is_none_or(|l| l.visible)
}

fn rect_to_aabb(r: Rect64) -> AABB<[f64; 2]> {
    AABB::from_corners([r.min_x(), r.min_y()], [r.max_x(), r.max_y()])
}

fn points_bounds(pts: &[Point64]) -> Option<Rect64> {
    let first = *pts.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x, first.y, first.x, first.y);
    for p in &pts[1..] {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Some(Rect64::new(min_x, min_y, max_x - min_x, max_y - min_y))
}

#[must_use]
pub fn polyline_distance(pts: &[Point64], p: Point64) -> f64 {
    if pts.is_empty() {
        return f64::INFINITY;
    }
    if pts.len() == 1 {
        return pts[0].distance(p);
    }
    let mut best = f64::INFINITY;
    for seg in pts.windows(2) {
        best = best.min(point_to_segment_distance(p, seg[0], seg[1]));
    }
    best
}

fn point_to_segment_distance(p: Point64, a: Point64, b: Point64) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj = Point64::new(a.x + t * dx, a.y + t * dy);
    p.distance(proj)
}
