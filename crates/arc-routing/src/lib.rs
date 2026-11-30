//! `arc-routing` — Headless, `wasm32`-clean boundary-aware orthogonal connector router.
//!
//! Uses an exact-integer quantized Hanan / visibility grid + A* search (`pathfinding`)
//! with bend penalties and **ancestor-boundary obstacle exemptions** so connectors route
//! cleanly into and out of nested Azure Subscriptions, Resource Groups, VNets, and Subnets.

use std::collections::{BTreeSet, HashSet};

use arc_core::{Connector, NodeId, Page, Point64, PortSide, Rect64};
use pathfinding::prelude::astar;

/// Quantization factor (`10` = 0.1 world-unit integer resolution) preventing float collinearity bugs.
const SCALE: f64 = 10.0;
const OBSTACLE_PAD: f64 = 10.0;
const STUB_LEN: f64 = 18.0;
const BEND_PENALTY: i64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Dir {
    None,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GridState {
    xi: usize,
    yi: usize,
    dir: Dir,
}

#[derive(Debug, Clone, Copy)]
struct IntRect {
    min_x: i64,
    min_y: i64,
    max_x: i64,
    max_y: i64,
}

impl IntRect {
    fn from_rect(r: Rect64, pad: f64) -> Self {
        let p = r.inflate(pad);
        Self {
            min_x: to_i(p.min_x()),
            min_y: to_i(p.min_y()),
            max_x: to_i(p.max_x()),
            max_y: to_i(p.max_y()),
        }
    }

    fn contains_strict(self, x: i64, y: i64) -> bool {
        x > self.min_x && x < self.max_x && y > self.min_y && y < self.max_y
    }

    fn blocks_segment(self, x1: i64, y1: i64, x2: i64, y2: i64) -> bool {
        if x1 == x2 {
            if x1 <= self.min_x || x1 >= self.max_x {
                return false;
            }
            let (lo, hi) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
            hi > self.min_y && lo < self.max_y
        } else {
            if y1 <= self.min_y || y1 >= self.max_y {
                return false;
            }
            let (lo, hi) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
            hi > self.min_x && lo < self.max_x
        }
    }
}

fn to_i(v: f64) -> i64 {
    (v * SCALE).round() as i64
}

fn from_i(v: i64) -> f64 {
    (v as f64) / SCALE
}

/// Route a single connector orthogonally across `page`, exempting ancestor boundaries of both
/// endpoints from solid obstacle avoidance.
#[must_use]
pub fn route_connector(page: &Page, connector: &Connector) -> Vec<Point64> {
    let (Some(src), Some(dst)) = (
        page.nodes.get(&connector.source.node_id),
        page.nodes.get(&connector.target.node_id),
    ) else {
        return Vec::new();
    };

    let (start_pt, start_side) = resolve_anchor(
        src,
        connector.source.port_id.as_deref(),
        dst.bounds.center(),
    );
    let (end_pt, end_side) = resolve_anchor(
        dst,
        connector.target.port_id.as_deref(),
        src.bounds.center(),
    );

    let start_stub = offset_stub(start_pt, start_side, STUB_LEN);
    let end_stub = offset_stub(end_pt, end_side, STUB_LEN);

    // Exempt endpoints and ALL their ancestor boundaries (Subscription -> RG -> VNet -> Subnet).
    let mut exempt: HashSet<NodeId> = HashSet::new();
    exempt.insert(src.id);
    exempt.insert(dst.id);
    for aid in page.ancestor_ids(src.id) {
        exempt.insert(aid);
    }
    for aid in page.ancestor_ids(dst.id) {
        exempt.insert(aid);
    }

    // Only consider obstacles inside the expanded search corridor to keep 500-2000 node graphs fast.
    let corridor = Rect64::new(
        start_stub.x.min(end_stub.x) - 240.0,
        start_stub.y.min(end_stub.y) - 240.0,
        (start_stub.x - end_stub.x).abs() + 480.0,
        (start_stub.y - end_stub.y).abs() + 480.0,
    );

    let mut obstacles = Vec::new();
    for node in page.nodes.values() {
        if exempt.contains(&node.id) || node.kind.is_boundary() {
            continue;
        }
        if node.bounds.intersects(corridor) {
            obstacles.push(IntRect::from_rect(node.bounds, OBSTACLE_PAD));
        }
    }

    // Build quantized Hanan visibility grid coordinates.
    let mut xs_set = BTreeSet::new();
    let mut ys_set = BTreeSet::new();
    let (sx, sy) = (to_i(start_stub.x), to_i(start_stub.y));
    let (ex, ey) = (to_i(end_stub.x), to_i(end_stub.y));
    xs_set.insert(sx);
    xs_set.insert(ex);
    xs_set.insert((sx + ex) / 2);
    ys_set.insert(sy);
    ys_set.insert(ey);
    ys_set.insert((sy + ey) / 2);

    for obs in &obstacles {
        xs_set.insert(obs.min_x);
        xs_set.insert(obs.max_x);
        ys_set.insert(obs.min_y);
        ys_set.insert(obs.max_y);
    }

    let xs: Vec<i64> = xs_set.into_iter().collect();
    let ys: Vec<i64> = ys_set.into_iter().collect();
    let sxi = xs.binary_search(&sx).unwrap_or(0);
    let syi = ys.binary_search(&sy).unwrap_or(0);
    let exi = xs.binary_search(&ex).unwrap_or(0);
    let eyi = ys.binary_search(&ey).unwrap_or(0);

    let start_state = GridState {
        xi: sxi,
        yi: syi,
        dir: Dir::None,
    };

    let result = astar(
        &start_state,
        |state| {
            let mut next = Vec::with_capacity(4);
            let x = xs[state.xi];
            let y = ys[state.yi];
            let neighbors = [
                (state.xi.checked_sub(1), Some(state.yi), Dir::Horizontal),
                (
                    (state.xi + 1 < xs.len()).then_some(state.xi + 1),
                    Some(state.yi),
                    Dir::Horizontal,
                ),
                (Some(state.xi), state.yi.checked_sub(1), Dir::Vertical),
                (
                    Some(state.xi),
                    (state.yi + 1 < ys.len()).then_some(state.yi + 1),
                    Dir::Vertical,
                ),
            ];
            for (nxi, nyi, ndir) in neighbors {
                if let (Some(nxi), Some(nyi)) = (nxi, nyi) {
                    let nx = xs[nxi];
                    let ny = ys[nyi];
                    let blocked = obstacles
                        .iter()
                        .any(|o| o.contains_strict(nx, ny) || o.blocks_segment(x, y, nx, ny));
                    if !blocked {
                        let dist = (nx - x).abs() + (ny - y).abs();
                        let bend = if state.dir != Dir::None && state.dir != ndir {
                            BEND_PENALTY
                        } else {
                            0
                        };
                        next.push((
                            GridState {
                                xi: nxi,
                                yi: nyi,
                                dir: ndir,
                            },
                            dist + bend,
                        ));
                    }
                }
            }
            next
        },
        |state| (xs[state.xi] - ex).abs() + (ys[state.yi] - ey).abs(),
        |state| state.xi == exi && state.yi == eyi,
    );

    let mut raw_pts = vec![start_pt];
    if let Some((path, _cost)) = result {
        for s in path {
            raw_pts.push(Point64::new(from_i(xs[s.xi]), from_i(ys[s.yi])));
        }
    } else {
        // Fallback orthogonal L/Z path if completely boxed in.
        raw_pts.push(start_stub);
        raw_pts.push(Point64::new(end_stub.x, start_stub.y));
        raw_pts.push(end_stub);
    }
    raw_pts.push(end_pt);
    simplify_collinear(raw_pts)
}

/// Re-route all orthogonal connectors on a page.
pub fn route_all_connectors(page: &mut Page) {
    let snapshot: Vec<_> = page.connectors.values().cloned().collect();
    for conn in snapshot {
        let waypoints = route_connector(page, &conn);
        if let Some(entry) = page.connectors.get_mut(&conn.id) {
            entry.waypoints = waypoints;
        }
    }
}

/// Incrementally re-route ONLY connectors impacted by `modified_nodes` during interactive drag
/// or resize, avoiding unnecessary global A* passes on 60–144 Hz pointer-move frames.
pub fn route_connectors_touching(page: &mut Page, modified_nodes: &[NodeId]) {
    if modified_nodes.is_empty() || page.connectors.is_empty() {
        return;
    }
    let modified_rects: Vec<Rect64> = modified_nodes
        .iter()
        .filter_map(|id| {
            page.nodes
                .get(id)
                .filter(|n| !n.kind.is_boundary())
                .map(|n| n.bounds.inflate(OBSTACLE_PAD + 4.0))
        })
        .collect();

    let affected: Vec<Connector> = page
        .connectors
        .values()
        .filter(|conn| {
            modified_nodes.contains(&conn.source.node_id)
                || modified_nodes.contains(&conn.target.node_id)
                || (!modified_rects.is_empty()
                    && connector_intersects_any(&conn.waypoints, &modified_rects))
        })
        .cloned()
        .collect();

    for conn in affected {
        let waypoints = route_connector(page, &conn);
        if let Some(entry) = page.connectors.get_mut(&conn.id) {
            entry.waypoints = waypoints;
        }
    }
}

fn connector_intersects_any(waypoints: &[Point64], rects: &[Rect64]) -> bool {
    for seg in waypoints.windows(2) {
        let seg_box = Rect64::new(
            seg[0].x.min(seg[1].x),
            seg[0].y.min(seg[1].y),
            (seg[0].x - seg[1].x).abs(),
            (seg[0].y - seg[1].y).abs(),
        );
        if rects.iter().any(|r| r.intersects(seg_box)) {
            return true;
        }
    }
    false
}

fn resolve_anchor(
    node: &arc_core::Node,
    port_id: Option<&str>,
    other_center: Point64,
) -> (Point64, PortSide) {
    if let Some(pid) = port_id
        && let Some(port) = node.ports.iter().find(|p| p.id == pid)
    {
        return (port.world_position(node.bounds), port.side);
    }
    let c = node.bounds.center();
    let dx = other_center.x - c.x;
    let dy = other_center.y - c.y;
    let side = if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            PortSide::East
        } else {
            PortSide::West
        }
    } else if dy >= 0.0 {
        PortSide::South
    } else {
        PortSide::North
    };
    let pt = match side {
        PortSide::North => Point64::new(c.x, node.bounds.min_y()),
        PortSide::South => Point64::new(c.x, node.bounds.max_y()),
        PortSide::East => Point64::new(node.bounds.max_x(), c.y),
        PortSide::West => Point64::new(node.bounds.min_x(), c.y),
    };
    (pt, side)
}

fn offset_stub(pt: Point64, side: PortSide, len: f64) -> Point64 {
    match side {
        PortSide::North => Point64::new(pt.x, pt.y - len),
        PortSide::South => Point64::new(pt.x, pt.y + len),
        PortSide::East => Point64::new(pt.x + len, pt.y),
        PortSide::West => Point64::new(pt.x - len, pt.y),
    }
}

fn simplify_collinear(pts: Vec<Point64>) -> Vec<Point64> {
    let mut dedup: Vec<Point64> = Vec::with_capacity(pts.len());
    for p in pts {
        if dedup.last().is_none_or(|last| last.distance(p) > 1e-4) {
            dedup.push(p);
        }
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out = vec![dedup[0]];
    for i in 1..dedup.len() - 1 {
        let a = *out.last().unwrap();
        let b = dedup[i];
        let c = dedup[i + 1];
        let same_x = (a.x - b.x).abs() < 1e-4 && (b.x - c.x).abs() < 1e-4;
        let same_y = (a.y - b.y).abs() < 1e-4 && (b.y - c.y).abs() < 1e-4;
        if !same_x && !same_y {
            out.push(b);
        }
    }
    out.push(*dedup.last().unwrap());
    out
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use arc_core::{BoundaryKind, IconRef, LayerKind, Node};

    use super::*;

    #[test]
    fn routes_around_obstacle_while_exempting_parent_vnet() {
        let mut page = Page::new("Azure Net");
        let layer = page.default_layer_id(LayerKind::Architecture);

        let vnet = Node::new_boundary(
            layer,
            BoundaryKind::VirtualNetwork,
            "vnet-prod",
            Rect64::new(0.0, 0.0, 500.0, 260.0),
        );
        let vnet_id = vnet.id;
        page.nodes.insert(vnet_id, vnet);

        let mut src = Node::new_icon(
            layer,
            "AGW",
            IconRef::new("azure-public", "application-gateways"),
            Rect64::new(40.0, 100.0, 64.0, 64.0),
        );
        src.parent = Some(vnet_id);
        let src_id = src.id;
        page.nodes.insert(src_id, src);

        let mut blocker = Node::new_icon(
            layer,
            "FW",
            IconRef::new("azure-public", "azure-firewall"),
            Rect64::new(200.0, 96.0, 64.0, 72.0),
        );
        blocker.parent = Some(vnet_id);
        let blocker_bounds = blocker.bounds;
        page.nodes.insert(blocker.id, blocker);

        let mut dst = Node::new_icon(
            layer,
            "AKS",
            IconRef::new("azure-public", "kubernetes-services"),
            Rect64::new(380.0, 100.0, 64.0, 64.0),
        );
        dst.parent = Some(vnet_id);
        let dst_id = dst.id;
        page.nodes.insert(dst_id, dst);

        let conn = Connector::new(layer, src_id, dst_id);
        let pts = route_connector(&page, &conn);
        assert!(
            pts.len() >= 4,
            "expected routed bends around obstacle: {pts:?}"
        );
        // Verify no routed segment passes through the interior of the blocker.
        let int_blocker = IntRect::from_rect(blocker_bounds, 0.0);
        for seg in pts.windows(2) {
            assert!(!int_blocker.blocks_segment(
                to_i(seg[0].x),
                to_i(seg[0].y),
                to_i(seg[1].x),
                to_i(seg[1].y),
            ));
        }
    }

    #[test]
    fn spike2_500_node_nested_azure_routing_is_fast() {
        let mut page = Page::new("500-Node Benchmark");
        let layer = page.default_layer_id(LayerKind::Architecture);
        let mut ids = Vec::with_capacity(500);
        for i in 0..500 {
            let col = i % 25;
            let row = i / 25;
            let node = Node::new_icon(
                layer,
                format!("svc-{i}"),
                IconRef::new("azure-public", "virtual-machine"),
                Rect64::new(f64::from(col) * 120.0, f64::from(row) * 110.0, 64.0, 64.0),
            );
            ids.push(node.id);
            page.nodes.insert(node.id, node);
        }

        // Route 10 incident connectors (representative of dragging a busy hub node).
        let start = Instant::now();
        for target_idx in [1, 25, 26, 50, 75, 100, 125, 150, 175, 200] {
            let conn = Connector::new(layer, ids[0], ids[target_idx]);
            let pts = route_connector(&page, &conn);
            assert!(pts.len() >= 2);
        }
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(
            elapsed_ms < 250.0,
            "routing 10 edges in 500-node graph took {elapsed_ms:.2} ms"
        );
    }
}
