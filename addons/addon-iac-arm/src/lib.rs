//! `addon-iac-arm` — Sandboxed Core-WASM Add-On (ABI v1) importing & exporting Microsoft Azure
//! ARM Template JSON and Azure Resource Graph JSON into The Arc's `TopologyGraph`.

use std::collections::BTreeMap;

use arc_core::BoundaryKind;
use arc_plugin_abi::{
    ARC_ABI_VERSION, PluginCapability, PluginManifest, PluginRequest, PluginResponse, TopologyEdge,
    TopologyGraph, TopologyNode, pack_ptr_len,
};
use serde_json::Value;

#[must_use]
pub fn manifest() -> PluginManifest {
    PluginManifest {
        id: "the-arc.iac.arm".to_string(),
        name: "Azure ARM & Resource Graph IaC".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        abi_version: ARC_ABI_VERSION,
        description: "Import/export Azure ARM Template JSON and Resource Graph JSON topologies."
            .to_string(),
        capabilities: vec![
            PluginCapability::IacImporter {
                format_id: "arm-json".to_string(),
                extensions: vec!["json".to_string()],
            },
            PluginCapability::IacExporter {
                format_id: "arm-json".to_string(),
                label: "Azure ARM Template (.json)".to_string(),
                extension: "json".to_string(),
            },
        ],
    }
}

#[must_use]
pub fn handle_request(req: PluginRequest) -> PluginResponse {
    match req {
        PluginRequest::ImportToTopology { files, .. } => {
            let mut graph = TopologyGraph {
                title: "Imported Azure ARM Topology".to_string(),
                ..TopologyGraph::default()
            };
            for (filename, content) in files {
                match serde_json::from_str::<Value>(&content) {
                    Ok(json) => parse_arm_or_graph_json(&filename, &json, &mut graph),
                    Err(e) => {
                        return PluginResponse::Error {
                            code: "ARM_JSON_PARSE".to_string(),
                            message: format!("{filename}: {e}"),
                        };
                    }
                }
            }
            PluginResponse::TopologyIr(graph)
        }
        PluginRequest::ExportFromDocument { document, .. } => {
            let mut resources = Vec::new();
            for page in &document.pages {
                for node in page.nodes.values() {
                    if let Some(meta) = &node.semantic {
                        resources.push(serde_json::json!({
                            "type": meta.resource_type,
                            "apiVersion": "2024-01-01",
                            "name": node.label,
                            "location": meta.region.clone().unwrap_or_else(|| "[resourceGroup().location]".into()),
                            "tags": meta.tags,
                            "properties": meta.properties,
                        }));
                    }
                }
            }
            let template = serde_json::json!({
                "$schema": "https://schema.management.azure.com/schemas/2019-04-01/deploymentTemplate.json#",
                "contentVersion": "1.0.0.0",
                "resources": resources
            });
            let mut out = BTreeMap::new();
            out.insert(
                "azuredeploy.json".to_string(),
                serde_json::to_string_pretty(&template).unwrap_or_default(),
            );
            PluginResponse::ExportedFiles(out)
        }
        _ => PluginResponse::Error {
            code: "UNSUPPORTED_OP".to_string(),
            message: "addon-iac-arm only handles ImportToTopology and ExportFromDocument"
                .to_string(),
        },
    }
}

fn parse_arm_or_graph_json(filename: &str, root: &Value, graph: &mut TopologyGraph) {
    // Support both ARM templates (`{ "resources": [...] }`) and Resource Graph / `az resource list` arrays.
    let items: &[Value] = if let Some(arr) = root.get("resources").and_then(Value::as_array) {
        arr.as_slice()
    } else if let Some(arr) = root.get("data").and_then(Value::as_array) {
        arr.as_slice()
    } else if let Some(arr) = root.as_array() {
        arr.as_slice()
    } else {
        return;
    };

    for (idx, item) in items.iter().enumerate() {
        let resource_type = item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("Microsoft.Resources/generic")
            .to_string();
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("resource-{idx}"));
        let external_key = item
            .get("id")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{filename}::{resource_type}::{name}"));
        let region = item
            .get("location")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let boundary_kind = infer_boundary_kind(&resource_type);

        let mut tags = BTreeMap::new();
        if let Some(obj) = item.get("tags").and_then(Value::as_object) {
            for (k, v) in obj {
                if let Some(sv) = v.as_str() {
                    tags.insert(k.clone(), sv.to_string());
                }
            }
        }

        // Wire ARM `dependsOn` edges.
        if let Some(deps) = item.get("dependsOn").and_then(Value::as_array) {
            for dep in deps {
                if let Some(dep_str) = dep.as_str() {
                    graph.edges.push(TopologyEdge {
                        source_external_key: external_key.clone(),
                        target_external_key: dep_str.to_string(),
                        label: Some("dependsOn".to_string()),
                    });
                }
            }
        }

        graph.nodes.push(TopologyNode {
            external_key,
            label: name,
            provider: "azure".to_string(),
            resource_type,
            parent_external_key: None,
            boundary_kind,
            region,
            sku: item
                .get("sku")
                .and_then(|s| s.get("name"))
                .and_then(Value::as_str)
                .map(ToString::to_string),
            cidr: None,
            tags,
            properties: BTreeMap::new(),
        });
    }
}

fn infer_boundary_kind(resource_type: &str) -> Option<BoundaryKind> {
    match resource_type.to_ascii_lowercase().as_str() {
        "microsoft.management/managementgroups" => Some(BoundaryKind::ManagementGroup),
        "microsoft.resources/subscriptions" => Some(BoundaryKind::Subscription),
        "microsoft.resources/resourcegroups" => Some(BoundaryKind::ResourceGroup),
        "microsoft.network/virtualnetworks" => Some(BoundaryKind::VirtualNetwork),
        "microsoft.network/virtualnetworks/subnets" => Some(BoundaryKind::Subnet),
        _ => None,
    }
}

// --- Core-WASM Guest FFI Exports (wasm32-unknown-unknown) ---
#[unsafe(no_mangle)]
pub extern "C" fn arc_abi_version() -> u32 {
    ARC_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn arc_alloc(len: u32) -> u32 {
    let mut buf = Vec::<u8>::with_capacity(len as usize);
    let ptr = buf.as_mut_ptr() as u32;
    std::mem::forget(buf);
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn arc_free(ptr: u32, len: u32) {
    #[allow(unsafe_code)]
    unsafe {
        let _ = Vec::from_raw_parts(ptr as *mut u8, 0, len as usize);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn arc_manifest() -> u64 {
    let bytes = serde_json::to_vec(&manifest()).unwrap_or_default();
    leak_bytes(bytes)
}

#[unsafe(no_mangle)]
pub extern "C" fn arc_invoke(ptr: u32, len: u32) -> u64 {
    #[allow(unsafe_code)]
    let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let resp = match serde_json::from_slice::<PluginRequest>(input) {
        Ok(req) => handle_request(req),
        Err(e) => PluginResponse::Error {
            code: "BAD_REQUEST".to_string(),
            message: e.to_string(),
        },
    };
    let bytes = serde_json::to_vec(&resp).unwrap_or_default();
    leak_bytes(bytes)
}

fn leak_bytes(bytes: Vec<u8>) -> u64 {
    let len = bytes.len() as u32;
    let ptr = bytes.as_ptr() as u32;
    std::mem::forget(bytes);
    pack_ptr_len(ptr, len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arm_template_resources() {
        let arm = r#"{
            "$schema": "https://schema.management.azure.com/schemas/2019-04-01/deploymentTemplate.json#",
            "contentVersion": "1.0.0.0",
            "resources": [
                {
                    "type": "Microsoft.Network/virtualNetworks",
                    "name": "vnet-hub",
                    "location": "eastus"
                },
                {
                    "type": "Microsoft.Compute/virtualMachines",
                    "name": "vm-web-01",
                    "location": "eastus"
                }
            ]
        }"#;
        let mut files = BTreeMap::new();
        files.insert("main.json".to_string(), arm.to_string());
        let resp = handle_request(PluginRequest::ImportToTopology {
            format: "arm-json".to_string(),
            files,
        });
        match resp {
            PluginResponse::TopologyIr(g) => {
                assert_eq!(g.nodes.len(), 2);
                assert_eq!(g.nodes[0].boundary_kind, Some(BoundaryKind::VirtualNetwork));
            }
            other => panic!("unexpected response: {other:?}"),
        }
    }
}
