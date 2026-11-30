//! `arc-layout` — Headless, `wasm32`-clean hierarchical compound auto-layout engine and
//! deterministic `external_key` IaC diff/re-import reconciliation.

use std::collections::{BTreeMap, BTreeSet};

use arc_assets::IconCatalog;
use arc_core::{Connector, LayerKind, Node, NodeId, Page, Rect64, ResourceMetadata, SyncStatus};
use arc_plugin_abi::TopologyGraph;

const ICON_W: f64 = 64.0;
const ICON_H: f64 = 64.0;
const CELL_GAP_X: f64 = 56.0;
const CELL_GAP_Y: f64 = 64.0;
const BOUNDARY_PAD: f64 = 32.0;
const BOUNDARY_HEADER: f64 = 36.0;

#[derive(Debug, Clone, Default)]
pub struct DiffSummary {
    pub preserved_manual_positions: usize,
    pub added_nodes: usize,
    pub updated_nodes: usize,
    pub orphaned_nodes: usize,
    pub added_edges: usize,
}

/// Apply an imported `TopologyGraph` (from ARM, Terraform, Bicep, or Resource Graph) to `page`.
/// - Matching `semantic.external_key` entries **preserve manual `(x, y)` bounds** when locked.
/// - Newly discovered resources are laid out hierarchically inside their parent boundaries.
/// - Missing keys are marked `SyncStatus::OrphanedInIac` rather than silently deleting manual work.
pub fn apply_topology_with_diff(
    page: &mut Page,
    topology: &TopologyGraph,
    catalog: &IconCatalog,
) -> DiffSummary {
    let arch_layer = page.default_layer_id(LayerKind::Architecture);
    let mut summary = DiffSummary::default();

    // Index existing nodes by deterministic `semantic.external_key`.
    let mut existing_by_key: BTreeMap<String, NodeId> = BTreeMap::new();
    for node in page.nodes.values() {
        if let Some(meta) = &node.semantic {
            existing_by_key.insert(meta.external_key.clone(), node.id);
        }
    }

    let mut incoming_keys: BTreeSet<String> = BTreeSet::new();
    let mut key_to_node_id: BTreeMap<String, NodeId> = BTreeMap::new();
    let mut newly_added_ids: BTreeSet<NodeId> = BTreeSet::new();

    // Pass 1: Upsert nodes.
    for tnode in &topology.nodes {
        incoming_keys.insert(tnode.external_key.clone());
        let icon_ref = catalog.resolve_icon_for_resource_type(&tnode.resource_type);
        let semantic = ResourceMetadata {
            external_key: tnode.external_key.clone(),
            provider: tnode.provider.clone(),
            resource_type: tnode.resource_type.clone(),
            region: tnode.region.clone(),
            sku: tnode.sku.clone(),
            cidr: tnode.cidr.clone(),
            tags: tnode.tags.clone(),
            properties: tnode.properties.clone(),
            sync_status: SyncStatus::Synced,
        };

        if let Some(&existing_id) = existing_by_key.get(&tnode.external_key) {
            if let Some(node) = page.nodes.get_mut(&existing_id) {
                node.label = tnode.label.clone();
                node.semantic = Some(semantic);
                if node.position_locked {
                    summary.preserved_manual_positions += 1;
                }
                summary.updated_nodes += 1;
            }
            key_to_node_id.insert(tnode.external_key.clone(), existing_id);
        } else {
            let mut node = if let Some(bkind) = tnode.boundary_kind {
                Node::new_boundary(
                    arch_layer,
                    bkind,
                    tnode.label.clone(),
                    Rect64::new(0.0, 0.0, 260.0, 180.0),
                )
            } else {
                Node::new_icon(
                    arch_layer,
                    tnode.label.clone(),
                    icon_ref,
                    Rect64::new(0.0, 0.0, ICON_W, ICON_H),
                )
            };
            node.semantic = Some(semantic);
            let nid = node.id;
            page.nodes.insert(nid, node);
            key_to_node_id.insert(tnode.external_key.clone(), nid);
            newly_added_ids.insert(nid);
            summary.added_nodes += 1;
        }
    }

    // Pass 2: Wire parent hierarchy (Subscription -> RG -> VNet -> Subnet -> Resources).
    for tnode in &topology.nodes {
        if let Some(&child_id) = key_to_node_id.get(&tnode.external_key) {
            let parent_id = tnode
                .parent_external_key
                .as_ref()
                .and_then(|pk| key_to_node_id.get(pk).copied());
            if let Some(node) = page.nodes.get_mut(&child_id) {
                node.parent = parent_id;
            }
        }
    }

    // Pass 3: Mark removed IaC nodes as orphaned (non-destructive!).
    for node in page.nodes.values_mut() {
        if let Some(meta) = &mut node.semantic
            && !incoming_keys.contains(&meta.external_key)
        {
            meta.sync_status = SyncStatus::OrphanedInIac;
            summary.orphaned_nodes += 1;
        }
    }

    // Pass 4: Upsert edges.
    for edge in &topology.edges {
        if let (Some(&src), Some(&dst)) = (
            key_to_node_id.get(&edge.source_external_key),
            key_to_node_id.get(&edge.target_external_key),
        ) {
            let already_exists = page
                .connectors
                .values()
                .any(|c| c.source.node_id == src && c.target.node_id == dst);
            if !already_exists {
                let mut conn = Connector::new(arch_layer, src, dst);
                conn.label = edge.label.clone();
                page.connectors.insert(conn.id, conn);
                summary.added_edges += 1;
            }
        }
    }

    // Pass 5: Run hierarchical compound auto-layout respecting `position_locked`.
    layout_compound_hierarchy(page, &newly_added_ids);
    summary
}

/// Recursively lay out root and nested boundary subtrees without overlapping,
/// leaving `position_locked` nodes untouched.
pub fn layout_compound_hierarchy(page: &mut Page, unlocked_only_hint: &BTreeSet<NodeId>) {
    let all_ids: Vec<NodeId> = page.nodes.keys().copied().collect();
    let mut children_map: BTreeMap<Option<NodeId>, Vec<NodeId>> = BTreeMap::new();
    for id in all_ids {
        let parent = page.nodes.get(&id).and_then(|n| n.parent);
        children_map.entry(parent).or_default().push(id);
    }

    let roots = children_map.get(&None).cloned().unwrap_or_default();
    let mut cursor_x = 48.0;
    let cursor_y = 48.0;

    for root_id in roots {
        let size = layout_subtree(
            page,
            root_id,
            cursor_x,
            cursor_y,
            &children_map,
            unlocked_only_hint,
        );
        cursor_x += size.0 + CELL_GAP_X;
    }
}

fn layout_subtree(
    page: &mut Page,
    node_id: NodeId,
    origin_x: f64,
    origin_y: f64,
    children_map: &BTreeMap<Option<NodeId>, Vec<NodeId>>,
    newly_added: &BTreeSet<NodeId>,
) -> (f64, f64) {
    let children = children_map
        .get(&Some(node_id))
        .cloned()
        .unwrap_or_default();
    let is_locked = page
        .nodes
        .get(&node_id)
        .is_some_and(|n| n.position_locked && !newly_added.contains(&node_id));

    if children.is_empty() {
        let Some(node) = page.nodes.get_mut(&node_id) else {
            return (ICON_W, ICON_H);
        };
        if !is_locked {
            node.bounds.x = origin_x;
            node.bounds.y = origin_y;
        }
        return (node.bounds.width, node.bounds.height);
    }

    // Lay out children in a clean grid inside this boundary box.
    let cols = ((children.len() as f64).sqrt().ceil() as usize).max(1);
    let base_x = if is_locked {
        page.nodes[&node_id].bounds.x + BOUNDARY_PAD
    } else {
        origin_x + BOUNDARY_PAD
    };
    let base_y = if is_locked {
        page.nodes[&node_id].bounds.y + BOUNDARY_HEADER + BOUNDARY_PAD * 0.5
    } else {
        origin_y + BOUNDARY_HEADER + BOUNDARY_PAD * 0.5
    };

    let mut col_x = base_x;
    let mut row_y = base_y;
    let mut row_max_h = 0.0_f64;
    let mut max_right = base_x + 180.0;
    let mut max_bottom = base_y + 100.0;

    for (idx, child_id) in children.into_iter().enumerate() {
        if idx > 0 && idx % cols == 0 {
            col_x = base_x;
            row_y += row_max_h + CELL_GAP_Y;
            row_max_h = 0.0;
        }
        let (cw, ch) = layout_subtree(page, child_id, col_x, row_y, children_map, newly_added);
        let actual = page.nodes[&child_id].bounds;
        max_right = max_right.max(actual.max_x());
        max_bottom = max_bottom.max(actual.max_y());
        col_x += cw + CELL_GAP_X;
        row_max_h = row_max_h.max(ch);
    }

    if let Some(node) = page.nodes.get_mut(&node_id) {
        if !is_locked {
            node.bounds.x = origin_x;
            node.bounds.y = origin_y;
        }
        node.bounds.width = (max_right - node.bounds.x + BOUNDARY_PAD).max(220.0);
        node.bounds.height = (max_bottom - node.bounds.y + BOUNDARY_PAD).max(140.0);
        (node.bounds.width, node.bounds.height)
    } else {
        (220.0, 140.0)
    }
}

#[cfg(test)]
mod tests {
    use arc_core::BoundaryKind;
    use arc_plugin_abi::{TopologyEdge, TopologyNode};

    use super::*;

    #[test]
    fn diff_reimport_preserves_manual_coordinates() {
        let catalog = IconCatalog::with_starter_pack();
        let mut page = Page::new("Landing Zone");

        let v1 = TopologyGraph {
            title: "Hub".into(),
            nodes: vec![
                TopologyNode {
                    external_key: "sub/rg/vnet-hub".into(),
                    label: "vnet-hub".into(),
                    provider: "azure".into(),
                    resource_type: "Microsoft.Network/virtualNetworks".into(),
                    parent_external_key: None,
                    boundary_kind: Some(BoundaryKind::VirtualNetwork),
                    region: Some("eastus".into()),
                    sku: None,
                    cidr: Some("10.0.0.0/16".into()),
                    tags: BTreeMap::new(),
                    properties: BTreeMap::new(),
                },
                TopologyNode {
                    external_key: "sub/rg/vm-01".into(),
                    label: "vm-01".into(),
                    provider: "azure".into(),
                    resource_type: "Microsoft.Compute/virtualMachines".into(),
                    parent_external_key: Some("sub/rg/vnet-hub".into()),
                    boundary_kind: None,
                    region: Some("eastus".into()),
                    sku: Some("Standard_D4s_v5".into()),
                    cidr: None,
                    tags: BTreeMap::new(),
                    properties: BTreeMap::new(),
                },
            ],
            edges: Vec::new(),
        };

        let s1 = apply_topology_with_diff(&mut page, &v1, &catalog);
        assert_eq!(s1.added_nodes, 2);

        // User manually repositions vm-01 and locks its position.
        let vm_id = page.nodes.values().find(|n| n.label == "vm-01").unwrap().id;
        page.nodes.get_mut(&vm_id).unwrap().bounds.x = 777.0;
        page.nodes.get_mut(&vm_id).unwrap().bounds.y = 333.0;
        page.nodes.get_mut(&vm_id).unwrap().position_locked = true;

        // Re-import with a second VM added and edge wired.
        let mut v2 = v1.clone();
        v2.nodes.push(TopologyNode {
            external_key: "sub/rg/sql-01".into(),
            label: "sql-01".into(),
            provider: "azure".into(),
            resource_type: "Microsoft.Sql/servers/databases".into(),
            parent_external_key: Some("sub/rg/vnet-hub".into()),
            boundary_kind: None,
            region: Some("eastus".into()),
            sku: None,
            cidr: None,
            tags: BTreeMap::new(),
            properties: BTreeMap::new(),
        });
        v2.edges.push(TopologyEdge {
            source_external_key: "sub/rg/vm-01".into(),
            target_external_key: "sub/rg/sql-01".into(),
            label: Some("TDS 1433".into()),
        });

        let s2 = apply_topology_with_diff(&mut page, &v2, &catalog);
        assert_eq!(s2.preserved_manual_positions, 1);
        assert_eq!(s2.added_nodes, 1);
        assert_eq!(s2.added_edges, 1);
        assert!((page.nodes[&vm_id].bounds.x - 777.0).abs() < 1e-6);
        assert!((page.nodes[&vm_id].bounds.y - 333.0).abs() < 1e-6);
    }
}
