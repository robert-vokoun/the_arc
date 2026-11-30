//! `arc-plugin-abi` — Versioned Core-WASM Add-On ABI v1 shared between host (`wasmtime` on Linux,
//! Web Worker on WASM) and sandboxed `wasm32-unknown-unknown` add-on modules.

use std::collections::BTreeMap;

use arc_core::{BoundaryKind, Document, Page, Rect64};
use serde::{Deserialize, Serialize};

/// ABI contract version checked before calling any guest entry point.
pub const ARC_ABI_VERSION: u32 = 1;

/// Pack a `(ptr, len)` pair into a single `u64` return value for Core-WASM FFI.
#[must_use]
pub const fn pack_ptr_len(ptr: u32, len: u32) -> u64 {
    ((ptr as u64) << 32) | (len as u64)
}

/// Unpack a `u64` FFI return value into `(ptr, len)`.
#[must_use]
pub const fn unpack_ptr_len(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginCapability {
    IacImporter {
        format_id: String,
        extensions: Vec<String>,
    },
    IacExporter {
        format_id: String,
        label: String,
        extension: String,
    },
    LayoutEngine {
        algorithm_id: String,
    },
    DiagramLinter,
    PackParser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub abi_version: u32,
    pub description: String,
    pub capabilities: Vec<PluginCapability>,
}

/// Normalized topology intermediate representation returned by IaC/diagram importer add-ons.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TopologyGraph {
    pub title: String,
    pub nodes: Vec<TopologyNode>,
    pub edges: Vec<TopologyEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopologyNode {
    /// Deterministic identity key (Azure Resource ID, Terraform address, or Bicep symbol).
    pub external_key: String,
    pub label: String,
    pub provider: String,
    pub resource_type: String,
    pub parent_external_key: Option<String>,
    pub boundary_kind: Option<BoundaryKind>,
    pub region: Option<String>,
    pub sku: Option<String>,
    pub cidr: Option<String>,
    pub tags: BTreeMap<String, String>,
    pub properties: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopologyEdge {
    pub source_external_key: String,
    pub target_external_key: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundsUpdate {
    pub external_key: String,
    pub bounds: Rect64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LintSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LintDiagnostic {
    pub rule_id: String,
    pub severity: LintSeverity,
    pub message: String,
    pub target_external_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginRequest {
    ImportToTopology {
        format: String,
        files: BTreeMap<String, String>,
    },
    ExportFromDocument {
        format: String,
        document: Document,
    },
    ComputeLayout {
        page: Page,
        existing_positions: BTreeMap<String, Rect64>,
    },
    LintDocument {
        document: Document,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginResponse {
    TopologyIr(TopologyGraph),
    ExportedFiles(BTreeMap<String, String>),
    LayoutPatch(Vec<BoundsUpdate>),
    Diagnostics(Vec<LintDiagnostic>),
    Error { code: String, message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ptr_len_packing_roundtrip() {
        let packed = pack_ptr_len(0x0010_4020, 4096);
        assert_eq!(unpack_ptr_len(packed), (0x0010_4020, 4096));
    }
}
