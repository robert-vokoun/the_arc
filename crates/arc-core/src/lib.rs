//! `arc-core` — Headless, `wasm32`-clean scene graph, semantic IR, multi-page `.arc.json`
//! serialization, and deterministic reversible undo/redo patch stack for The Arc.

pub mod history;
pub mod model;

pub use history::{
    HistoryStack, PatchOp, Transaction, build_delete_nodes_tx, build_delete_stroke_tx,
};
pub use model::*;
