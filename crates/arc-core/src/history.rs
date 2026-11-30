use serde::{Deserialize, Serialize};

use crate::model::{
    Connector, CoreError, Document, EdgeId, FreehandStroke, Node, NodeId, PageId, Rect64,
    ResourceMetadata, StrokeId,
};

/// Atomic, deterministic, reversible mutation operation (CRDT-ready).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PatchOp {
    InsertNode {
        page_id: PageId,
        node: Node,
    },
    RemoveNode {
        page_id: PageId,
        node: Node,
    },
    SetNodeBounds {
        page_id: PageId,
        node_id: NodeId,
        old_bounds: Rect64,
        new_bounds: Rect64,
    },
    ReparentNode {
        page_id: PageId,
        node_id: NodeId,
        old_parent: Option<NodeId>,
        new_parent: Option<NodeId>,
    },
    SetNodeLabel {
        page_id: PageId,
        node_id: NodeId,
        old_label: String,
        new_label: String,
    },
    SetNodeMetadata {
        page_id: PageId,
        node_id: NodeId,
        old_metadata: Option<ResourceMetadata>,
        new_metadata: Option<ResourceMetadata>,
    },
    InsertConnector {
        page_id: PageId,
        connector: Connector,
    },
    RemoveConnector {
        page_id: PageId,
        connector: Connector,
    },
    InsertStroke {
        page_id: PageId,
        stroke: FreehandStroke,
    },
    RemoveStroke {
        page_id: PageId,
        stroke: FreehandStroke,
    },
}

impl PatchOp {
    /// Return the exact inverse operation for undo/redo symmetry.
    #[must_use]
    pub fn invert(&self) -> Self {
        match self.clone() {
            Self::InsertNode { page_id, node } => Self::RemoveNode { page_id, node },
            Self::RemoveNode { page_id, node } => Self::InsertNode { page_id, node },
            Self::SetNodeBounds {
                page_id,
                node_id,
                old_bounds,
                new_bounds,
            } => Self::SetNodeBounds {
                page_id,
                node_id,
                old_bounds: new_bounds,
                new_bounds: old_bounds,
            },
            Self::ReparentNode {
                page_id,
                node_id,
                old_parent,
                new_parent,
            } => Self::ReparentNode {
                page_id,
                node_id,
                old_parent: new_parent,
                new_parent: old_parent,
            },
            Self::SetNodeLabel {
                page_id,
                node_id,
                old_label,
                new_label,
            } => Self::SetNodeLabel {
                page_id,
                node_id,
                old_label: new_label,
                new_label: old_label,
            },
            Self::SetNodeMetadata {
                page_id,
                node_id,
                old_metadata,
                new_metadata,
            } => Self::SetNodeMetadata {
                page_id,
                node_id,
                old_metadata: new_metadata,
                new_metadata: old_metadata,
            },
            Self::InsertConnector { page_id, connector } => {
                Self::RemoveConnector { page_id, connector }
            }
            Self::RemoveConnector { page_id, connector } => {
                Self::InsertConnector { page_id, connector }
            }
            Self::InsertStroke { page_id, stroke } => Self::RemoveStroke { page_id, stroke },
            Self::RemoveStroke { page_id, stroke } => Self::InsertStroke { page_id, stroke },
        }
    }

    pub fn apply(&self, doc: &mut Document) -> Result<(), CoreError> {
        match self {
            Self::InsertNode { page_id, node } => {
                let page = doc.page_mut(*page_id)?;
                page.nodes.insert(node.id, node.clone());
            }
            Self::RemoveNode { page_id, node } => {
                let page = doc.page_mut(*page_id)?;
                page.nodes.remove(&node.id);
            }
            Self::SetNodeBounds {
                page_id,
                node_id,
                new_bounds,
                ..
            } => {
                let page = doc.page_mut(*page_id)?;
                let node = page
                    .nodes
                    .get_mut(node_id)
                    .ok_or(CoreError::NodeNotFound(*node_id))?;
                node.bounds = *new_bounds;
            }
            Self::ReparentNode {
                page_id,
                node_id,
                new_parent,
                ..
            } => {
                let page = doc.page_mut(*page_id)?;
                let node = page
                    .nodes
                    .get_mut(node_id)
                    .ok_or(CoreError::NodeNotFound(*node_id))?;
                node.parent = *new_parent;
            }
            Self::SetNodeLabel {
                page_id,
                node_id,
                new_label,
                ..
            } => {
                let page = doc.page_mut(*page_id)?;
                let node = page
                    .nodes
                    .get_mut(node_id)
                    .ok_or(CoreError::NodeNotFound(*node_id))?;
                node.label = new_label.clone();
            }
            Self::SetNodeMetadata {
                page_id,
                node_id,
                new_metadata,
                ..
            } => {
                let page = doc.page_mut(*page_id)?;
                let node = page
                    .nodes
                    .get_mut(node_id)
                    .ok_or(CoreError::NodeNotFound(*node_id))?;
                node.semantic = new_metadata.clone();
            }
            Self::InsertConnector { page_id, connector } => {
                let page = doc.page_mut(*page_id)?;
                page.connectors.insert(connector.id, connector.clone());
            }
            Self::RemoveConnector { page_id, connector } => {
                let page = doc.page_mut(*page_id)?;
                page.connectors.remove(&connector.id);
            }
            Self::InsertStroke { page_id, stroke } => {
                let page = doc.page_mut(*page_id)?;
                page.strokes.insert(stroke.id, stroke.clone());
            }
            Self::RemoveStroke { page_id, stroke } => {
                let page = doc.page_mut(*page_id)?;
                page.strokes.remove(&stroke.id);
            }
        }
        Ok(())
    }
}

/// Group of atomic `PatchOp`s undone/redone as a single user action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub label: String,
    pub ops: Vec<PatchOp>,
}

impl Transaction {
    #[must_use]
    pub fn new(label: impl Into<String>, ops: Vec<PatchOp>) -> Self {
        Self {
            label: label.into(),
            ops,
        }
    }

    pub fn apply(&self, doc: &mut Document) -> Result<(), CoreError> {
        for op in &self.ops {
            op.apply(doc)?;
        }
        Ok(())
    }

    pub fn undo(&self, doc: &mut Document) -> Result<(), CoreError> {
        for op in self.ops.iter().rev() {
            op.invert().apply(doc)?;
        }
        Ok(())
    }
}

/// Bounded undo/redo history stack supporting coalesced transactions.
#[derive(Debug, Clone, Default)]
pub struct HistoryStack {
    undo_stack: Vec<Transaction>,
    redo_stack: Vec<Transaction>,
    max_entries: usize,
}

impl HistoryStack {
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// Execute and record a transaction, clearing the redo stack.
    pub fn execute(&mut self, doc: &mut Document, tx: Transaction) -> Result<(), CoreError> {
        if tx.ops.is_empty() {
            return Ok(());
        }
        tx.apply(doc)?;
        self.redo_stack.clear();
        self.undo_stack.push(tx);
        if self.undo_stack.len() > self.max_entries {
            let overflow = self.undo_stack.len() - self.max_entries;
            self.undo_stack.drain(0..overflow);
        }
        Ok(())
    }

    /// Record a transaction whose ops were ALREADY applied interactively (e.g. end of drag).
    pub fn push_applied(&mut self, tx: Transaction) {
        if tx.ops.is_empty() {
            return;
        }
        self.redo_stack.clear();
        self.undo_stack.push(tx);
        if self.undo_stack.len() > self.max_entries {
            let overflow = self.undo_stack.len() - self.max_entries;
            self.undo_stack.drain(0..overflow);
        }
    }

    pub fn undo(&mut self, doc: &mut Document) -> Result<bool, CoreError> {
        let Some(tx) = self.undo_stack.pop() else {
            return Ok(false);
        };
        tx.undo(doc)?;
        self.redo_stack.push(tx);
        Ok(true)
    }

    pub fn redo(&mut self, doc: &mut Document) -> Result<bool, CoreError> {
        let Some(tx) = self.redo_stack.pop() else {
            return Ok(false);
        };
        tx.apply(doc)?;
        self.undo_stack.push(tx);
        Ok(true)
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

/// Helper to build a delete-node transaction that also cleans up dangling connectors.
#[must_use]
pub fn build_delete_nodes_tx(
    doc: &Document,
    page_id: PageId,
    node_ids: &[NodeId],
) -> Option<Transaction> {
    let page = doc.page(page_id).ok()?;
    let mut ops = Vec::new();
    let mut removed_edges: Vec<EdgeId> = Vec::new();

    for connector in page.connectors.values() {
        if node_ids.contains(&connector.source.node_id)
            || node_ids.contains(&connector.target.node_id)
        {
            removed_edges.push(connector.id);
            ops.push(PatchOp::RemoveConnector {
                page_id,
                connector: connector.clone(),
            });
        }
    }

    for &nid in node_ids {
        if let Some(node) = page.nodes.get(&nid) {
            ops.push(PatchOp::RemoveNode {
                page_id,
                node: node.clone(),
            });
        }
    }

    if ops.is_empty() {
        None
    } else {
        let _ = removed_edges;
        Some(Transaction::new("Delete selection", ops))
    }
}

/// Helper to build a delete-stroke transaction.
#[must_use]
pub fn build_delete_stroke_tx(
    doc: &Document,
    page_id: PageId,
    stroke_id: StrokeId,
) -> Option<Transaction> {
    let page = doc.page(page_id).ok()?;
    let stroke = page.strokes.get(&stroke_id)?.clone();
    Some(Transaction::new(
        "Delete stroke",
        vec![PatchOp::RemoveStroke { page_id, stroke }],
    ))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::model::{BoundaryKind, IconRef, LayerKind};

    #[test]
    fn json_roundtrip_is_deterministic() {
        let mut doc = Document::new("Azure Hub-Spoke");
        let page_id = doc.pages[0].id;
        let layer_id = doc.pages[0].default_layer_id(LayerKind::Architecture);
        let vnet = Node::new_boundary(
            layer_id,
            BoundaryKind::VirtualNetwork,
            "vnet-hub",
            Rect64::new(0.0, 0.0, 400.0, 300.0),
        );
        let vm = Node::new_icon(
            layer_id,
            "vm-web-01",
            IconRef::new("azure-public", "virtual-machine"),
            Rect64::new(40.0, 60.0, 64.0, 64.0),
        );
        let mut history = HistoryStack::new(100);
        history
            .execute(
                &mut doc,
                Transaction::new(
                    "Add hub nodes",
                    vec![
                        PatchOp::InsertNode {
                            page_id,
                            node: vnet,
                        },
                        PatchOp::InsertNode { page_id, node: vm },
                    ],
                ),
            )
            .expect("tx apply");

        let json_a = doc.to_json_pretty().expect("serialize a");
        let parsed = Document::from_json_str(&json_a).expect("deserialize");
        let json_b = parsed.to_json_pretty().expect("serialize b");
        assert_eq!(json_a, json_b);
        assert_eq!(doc, parsed);
    }

    proptest! {
        #[test]
        fn undo_redo_always_restores_exact_document(moves in prop::collection::vec((-500i32..500, -500i32..500), 1..25)) {
            let mut doc = Document::new("Fuzz");
            let page_id = doc.pages[0].id;
            let layer_id = doc.pages[0].default_layer_id(LayerKind::Architecture);
            let node = Node::new_icon(
                layer_id,
                "aks",
                IconRef::new("azure-public", "kubernetes-services"),
                Rect64::new(0.0, 0.0, 64.0, 64.0),
            );
            let node_id = node.id;
            let mut history = HistoryStack::new(256);

            let initial_empty = doc.clone();
            history.execute(&mut doc, Transaction::new("Insert", vec![PatchOp::InsertNode { page_id, node }])).unwrap();

            for (dx, dy) in &moves {
                let old_bounds = doc.pages[0].nodes[&node_id].bounds;
                let new_bounds = old_bounds.translate(f64::from(*dx), f64::from(*dy));
                history.execute(
                    &mut doc,
                    Transaction::new(
                        "Move",
                        vec![PatchOp::SetNodeBounds {
                            page_id,
                            node_id,
                            old_bounds,
                            new_bounds,
                        }],
                    ),
                ).unwrap();
            }

            let final_state = doc.clone();
            while history.undo(&mut doc).unwrap() {}
            prop_assert_eq!(&doc, &initial_empty);

            while history.redo(&mut doc).unwrap() {}
            prop_assert_eq!(&doc, &final_state);
        }
    }
}
