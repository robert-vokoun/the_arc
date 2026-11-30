//! Built-in MIT / Apache-2.0 open-source vector stencil packs for Cloud/Azure architecture,
//! Networking & Hybrid infrastructure, and General Flowchart shapes.

use std::collections::BTreeMap;

use crate::{IconEntry, IconPack, namespace_svg_ids};

struct Spec<'a> {
    slug: &'a str,
    name: &'a str,
    category: &'a str,
    aliases: &'a [&'a str],
    resource_type: Option<&'a str>,
    body: &'a str,
}

fn wrap_svg(stroke: &str, fill: &str, body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none" stroke="{stroke}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="56" height="56" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="2"/>{body}</svg>"##
    )
}

fn make_pack(pack_id: &str, display_name: &str, specs: &[Spec<'_>]) -> IconPack {
    let mut icons = BTreeMap::new();
    for s in specs {
        let raw_svg = s.body.to_string();
        let prefix = format!(
            "arc_{}_{}",
            pack_id.replace('-', "_"),
            s.slug.replace('-', "_")
        );
        icons.insert(
            s.slug.to_string(),
            IconEntry {
                pack_id: pack_id.to_string(),
                slug: s.slug.to_string(),
                display_name: s.name.to_string(),
                category: s.category.to_string(),
                aliases: s.aliases.iter().map(|a| (*a).to_string()).collect(),
                resource_type: s.resource_type.map(ToString::to_string),
                svg: namespace_svg_ids(&raw_svg, &prefix),
            },
        );
    }
    IconPack {
        pack_id: pack_id.to_string(),
        display_name: display_name.to_string(),
        version: "1.0.0".to_string(),
        license_note: "MIT OR Apache-2.0 (Clean Open-Source Vector Stencils)".to_string(),
        icons,
    }
}

pub fn build_all_builtin_packs() -> Vec<IconPack> {
    vec![
        build_starter_compat_pack(),
        build_cloud_architecture_pack(),
        build_networking_pack(),
        build_diagram_shapes_pack(),
    ]
}

fn build_starter_compat_pack() -> IconPack {
    let specs = [
        Spec {
            slug: "cloud",
            name: "Cloud Service",
            category: "Cloud & General",
            aliases: &["cloud", "saas", "paas"],
            resource_type: None,
            body: &wrap_svg(
                "#0284c7",
                "#e0f2fe",
                r##"<path d="M20 44h24a9 9 0 0 0 1.5-17.8A13 13 0 0 0 20 24a10 10 0 0 0 0 20z" fill="#bae6fd"/>"##,
            ),
        },
        Spec {
            slug: "server",
            name: "Compute Host",
            category: "Compute",
            aliases: &["vm", "server", "host", "node"],
            resource_type: None,
            body: &wrap_svg(
                "#1d4ed8",
                "#dbeafe",
                r##"<rect x="14" y="15" width="36" height="14" rx="3" fill="#bfdbfe"/><rect x="14" y="35" width="36" height="14" rx="3" fill="#bfdbfe"/><circle cx="21" cy="22" r="2" fill="#1d4ed8"/><circle cx="21" cy="42" r="2" fill="#1d4ed8"/>"##,
            ),
        },
        Spec {
            slug: "container",
            name: "Container Workload",
            category: "Containers",
            aliases: &["aks", "k8s", "docker", "pod"],
            resource_type: None,
            body: &wrap_svg(
                "#4338ca",
                "#e0e7ff",
                r##"<polygon points="32,12 50,22 50,42 32,52 14,42 14,22" fill="#c7d2fe"/><line x1="32" y1="32" x2="32" y2="52"/><line x1="32" y1="32" x2="50" y2="22"/><line x1="32" y1="32" x2="14" y2="22"/>"##,
            ),
        },
        Spec {
            slug: "database",
            name: "Relational Database",
            category: "Databases & Analytics",
            aliases: &["sql", "db", "rdbms"],
            resource_type: None,
            body: &wrap_svg(
                "#15803d",
                "#dcfce7",
                r##"<ellipse cx="32" cy="19" rx="16" ry="6" fill="#bbf7d0"/><path d="M16 19v26c0 3.3 7.2 6 16 6s16-2.7 16-6V19"/><path d="M16 32c0 3.3 7.2 6 16 6s16-2.7 16-6"/>"##,
            ),
        },
        Spec {
            slug: "storage",
            name: "Storage Volume",
            category: "Storage",
            aliases: &["blob", "bucket", "disk"],
            resource_type: None,
            body: &wrap_svg(
                "#b45309",
                "#fef3c7",
                r##"<rect x="14" y="16" width="36" height="32" rx="4" fill="#fde68a"/><line x1="14" y1="27" x2="50" y2="27"/><line x1="14" y1="38" x2="50" y2="38"/>"##,
            ),
        },
        Spec {
            slug: "router",
            name: "Virtual Router",
            category: "Networking",
            aliases: &["router", "gateway", "vnet"],
            resource_type: None,
            body: &wrap_svg(
                "#0e7490",
                "#cffafe",
                r##"<circle cx="32" cy="32" r="18" fill="#a5f3fc"/><line x1="20" y1="32" x2="44" y2="32"/><line x1="32" y1="20" x2="32" y2="44"/>"##,
            ),
        },
        Spec {
            slug: "shield",
            name: "Security Guard",
            category: "Security & Identity",
            aliases: &["security", "defender", "guard"],
            resource_type: None,
            body: &wrap_svg(
                "#b91c1c",
                "#fee2e2",
                r##"<path d="M32 12l16 6v12c0 11-7 18-16 22-9-4-16-11-16-22V18l16-6z" fill="#fecaca"/>"##,
            ),
        },
    ];
    make_pack("starter", "Core Cloud Essentials (MIT)", &specs)
}

fn build_cloud_architecture_pack() -> IconPack {
    let vm = wrap_svg(
        "#0078d4",
        "#e0f2fe",
        r##"<rect x="14" y="14" width="36" height="26" rx="3" fill="#bae6fd"/><line x1="24" y1="48" x2="40" y2="48"/><line x1="32" y1="40" x2="32" y2="48"/><text x="32" y="31" text-anchor="middle" font-family="sans-serif" font-size="11" font-weight="bold" fill="#0078d4" stroke="none">VM</text>"##,
    );
    let vmss = wrap_svg(
        "#0078d4",
        "#e0f2fe",
        r##"<rect x="18" y="14" width="30" height="22" rx="3" fill="#bae6fd"/><rect x="14" y="20" width="30" height="22" rx="3" fill="#e0f2fe"/><rect x="10" y="26" width="30" height="22" rx="3" fill="#bae6fd"/>"##,
    );
    let app_svc = wrap_svg(
        "#0284c7",
        "#e0f2fe",
        r##"<circle cx="32" cy="32" r="18" fill="#bae6fd"/><ellipse cx="32" cy="32" rx="8" ry="18"/><line x1="14" y1="32" x2="50" y2="32"/>"##,
    );
    let func_app = wrap_svg(
        "#d97706",
        "#fef3c7",
        r##"<polygon points="35,12 19,34 31,34 27,52 45,28 33,28" fill="#fde68a"/>"##,
    );
    let batch = wrap_svg(
        "#2563eb",
        "#dbeafe",
        r##"<rect x="14" y="14" width="36" height="10" rx="2"/><rect x="14" y="27" width="36" height="10" rx="2"/><rect x="14" y="40" width="24" height="10" rx="2"/><polyline points="42,45 46,49 52,41"/>"##,
    );
    let aks = wrap_svg(
        "#4f46e5",
        "#e0e7ff",
        r##"<polygon points="32,11 50,21 50,43 32,53 14,43 14,21" fill="#c7d2fe"/><circle cx="32" cy="32" r="7" fill="#4f46e5"/><line x1="32" y1="11" x2="32" y2="25"/><line x1="50" y1="21" x2="38" y2="28"/><line x1="14" y1="21" x2="26" y2="28"/>"##,
    );
    let acr = wrap_svg(
        "#4338ca",
        "#e0e7ff",
        r##"<rect x="14" y="16" width="16" height="14" rx="2" fill="#c7d2fe"/><rect x="34" y="16" width="16" height="14" rx="2" fill="#c7d2fe"/><rect x="24" y="34" width="16" height="14" rx="2" fill="#c7d2fe"/>"##,
    );
    let aci = wrap_svg(
        "#6366f1",
        "#eef2ff",
        r##"<rect x="16" y="18" width="32" height="28" rx="4" fill="#c7d2fe"/><line x1="24" y1="18" x2="24" y2="46"/><line x1="32" y1="18" x2="32" y2="46"/><line x1="40" y1="18" x2="40" y2="46"/>"##,
    );
    let sql = wrap_svg(
        "#059669",
        "#d1fae5",
        r##"<ellipse cx="32" cy="18" rx="16" ry="6" fill="#a7f3d0"/><path d="M16 18v28c0 3.3 7.2 6 16 6s16-2.7 16-6V18"/><text x="32" y="38" text-anchor="middle" font-family="sans-serif" font-size="10" font-weight="bold" fill="#065f46" stroke="none">SQL</text>"##,
    );
    let cosmos = wrap_svg(
        "#0d9488",
        "#ccfbf1",
        r##"<circle cx="32" cy="32" r="10" fill="#99f6e4"/><ellipse cx="32" cy="32" rx="22" ry="8" transform="rotate(-28 32 32)"/><ellipse cx="32" cy="32" rx="22" ry="8" transform="rotate(28 32 32)"/>"##,
    );
    let redis = wrap_svg(
        "#dc2626",
        "#fee2e2",
        r##"<polygon points="32,13 50,22 32,31 14,22" fill="#fecaca"/><polyline points="14,31 32,40 50,31"/><polyline points="14,40 32,49 50,40"/>"##,
    );
    let postgres = wrap_svg(
        "#1d4ed8",
        "#dbeafe",
        r##"<ellipse cx="32" cy="18" rx="16" ry="6" fill="#bfdbfe"/><path d="M16 18v28c0 3.3 7.2 6 16 6s16-2.7 16-6V18"/><path d="M16 28c0 3.3 7.2 6 16 6s16-2.7 16-6"/><path d="M16 37c0 3.3 7.2 6 16 6s16-2.7 16-6"/>"##,
    );
    let warehouse = wrap_svg(
        "#0f766e",
        "#ccfbf1",
        r##"<polygon points="32,12 52,24 52,50 12,50 12,24" fill="#99f6e4"/><rect x="20" y="30" width="8" height="20"/><rect x="36" y="30" width="8" height="20"/>"##,
    );
    let stream = wrap_svg(
        "#7c3aed",
        "#ede9fe",
        r##"<path d="M14 22h26l6-6m-6 6l6 6"/><path d="M14 32h32"/><path d="M14 42h26l6-6m-6 6l6 6"/>"##,
    );
    let storage_acc = wrap_svg(
        "#d97706",
        "#fef3c7",
        r##"<rect x="13" y="15" width="38" height="34" rx="4" fill="#fde68a"/><line x1="13" y1="25" x2="51" y2="25"/><circle cx="20" cy="20" r="1.5" fill="#d97706"/><rect x="20" y="31" width="24" height="12" rx="2"/>"##,
    );
    let blob = wrap_svg(
        "#b45309",
        "#fef3c7",
        r##"<circle cx="24" cy="26" r="8" fill="#fde68a"/><circle cx="40" cy="28" r="7" fill="#fde68a"/><circle cx="31" cy="40" r="9" fill="#fde68a"/>"##,
    );
    let files = wrap_svg(
        "#ca8a04",
        "#fef9c3",
        r##"<path d="M14 20h14l4 5h18v23H14z" fill="#fef08a"/>"##,
    );
    let disk = wrap_svg(
        "#475569",
        "#f1f5f9",
        r##"<circle cx="32" cy="32" r="18" fill="#cbd5e1"/><circle cx="32" cy="32" r="5" fill="#475569"/>"##,
    );
    let apim = wrap_svg(
        "#7c3aed",
        "#ede9fe",
        r##"<rect x="12" y="22" width="14" height="20" rx="3" fill="#ddd6fe"/><rect x="38" y="22" width="14" height="20" rx="3" fill="#ddd6fe"/><line x1="26" y1="28" x2="38" y2="28"/><line x1="26" y1="36" x2="38" y2="36"/>"##,
    );
    let service_bus = wrap_svg(
        "#9333ea",
        "#f3e8ff",
        r##"<rect x="14" y="18" width="36" height="10" rx="3" fill="#e9d5ff"/><rect x="14" y="36" width="36" height="10" rx="3" fill="#e9d5ff"/><polyline points="28,28 32,36 36,28"/>"##,
    );
    let event_grid = wrap_svg(
        "#c026d3",
        "#fae8ff",
        r##"<circle cx="18" cy="32" r="5" fill="#f5d0fe"/><circle cx="46" cy="18" r="5" fill="#f5d0fe"/><circle cx="46" cy="32" r="5" fill="#f5d0fe"/><circle cx="46" cy="46" r="5" fill="#f5d0fe"/><line x1="23" y1="30" x2="41" y2="20"/><line x1="23" y1="32" x2="41" y2="32"/><line x1="23" y1="34" x2="41" y2="44"/>"##,
    );
    let ai_foundry = wrap_svg(
        "#db2777",
        "#fce7f3",
        r##"<polygon points="32,12 37,26 52,32 37,38 32,52 27,38 12,32 27,26" fill="#fbcfe8"/>"##,
    );
    let key_vault = wrap_svg(
        "#eab308",
        "#fefce8",
        r##"<circle cx="25" cy="32" r="9" fill="#fef08a"/><line x1="34" y1="32" x2="50" y2="32"/><line x1="44" y1="32" x2="44" y2="40"/><line x1="49" y1="32" x2="49" y2="38"/>"##,
    );
    let entra = wrap_svg(
        "#0284c7",
        "#e0f2fe",
        r##"<polygon points="32,12 50,34 32,52 14,34" fill="#bae6fd"/><line x1="32" y1="12" x2="32" y2="52"/>"##,
    );
    let monitor = wrap_svg(
        "#2563eb",
        "#dbeafe",
        r##"<polyline points="12,36 22,36 27,20 35,44 41,30 52,30"/>"##,
    );
    let policy = wrap_svg(
        "#475569",
        "#f1f5f9",
        r##"<path d="M32 12l16 6v12c0 11-7 18-16 22-9-4-16-11-16-22V18l16-6z" fill="#e2e8f0"/><polyline points="24,32 30,38 40,26"/>"##,
    );

    let specs = [
        Spec {
            slug: "virtual-machine",
            name: "Virtual Machine (VM)",
            category: "Compute",
            aliases: &["vm", "iaas", "linux", "windows", "compute"],
            resource_type: Some("Microsoft.Compute/virtualMachines"),
            body: &vm,
        },
        Spec {
            slug: "vm-scale-set",
            name: "VM Scale Set (VMSS)",
            category: "Compute",
            aliases: &["vmss", "autoscale", "compute"],
            resource_type: Some("Microsoft.Compute/virtualMachineScaleSets"),
            body: &vmss,
        },
        Spec {
            slug: "app-services",
            name: "App Service / Web App",
            category: "Compute",
            aliases: &["webapp", "app service", "paas", "web"],
            resource_type: Some("Microsoft.Web/sites"),
            body: &app_svc,
        },
        Spec {
            slug: "function-apps",
            name: "Function App (Serverless)",
            category: "Compute",
            aliases: &["function", "lambda", "serverless", "faas"],
            resource_type: Some("Microsoft.Web/sites/functions"),
            body: &func_app,
        },
        Spec {
            slug: "batch-jobs",
            name: "Batch / Background Worker",
            category: "Compute",
            aliases: &["batch", "worker", "cron", "job"],
            resource_type: Some("Microsoft.Batch/batchAccounts"),
            body: &batch,
        },
        Spec {
            slug: "kubernetes-services",
            name: "Kubernetes Service (AKS)",
            category: "Containers",
            aliases: &["aks", "k8s", "kubernetes", "cluster"],
            resource_type: Some("Microsoft.ContainerService/managedClusters"),
            body: &aks,
        },
        Spec {
            slug: "container-registry",
            name: "Container Registry (ACR)",
            category: "Containers",
            aliases: &["acr", "registry", "docker", "oci"],
            resource_type: Some("Microsoft.ContainerRegistry/registries"),
            body: &acr,
        },
        Spec {
            slug: "container-instances",
            name: "Container Instances (ACI)",
            category: "Containers",
            aliases: &["aci", "containerapp", "aca", "pod"],
            resource_type: Some("Microsoft.ContainerInstance/containerGroups"),
            body: &aci,
        },
        Spec {
            slug: "sql-database",
            name: "Azure SQL Database",
            category: "Databases & Analytics",
            aliases: &["sql", "mssql", "database", "rdbms"],
            resource_type: Some("Microsoft.Sql/servers/databases"),
            body: &sql,
        },
        Spec {
            slug: "cosmos-db",
            name: "Cosmos DB (NoSQL)",
            category: "Databases & Analytics",
            aliases: &["cosmos", "nosql", "mongo", "documentdb"],
            resource_type: Some("Microsoft.DocumentDB/databaseAccounts"),
            body: &cosmos,
        },
        Spec {
            slug: "redis-cache",
            name: "Managed Redis Cache",
            category: "Databases & Analytics",
            aliases: &["redis", "cache", "in-memory"],
            resource_type: Some("Microsoft.Cache/redis"),
            body: &redis,
        },
        Spec {
            slug: "postgresql-flexible",
            name: "PostgreSQL / MySQL Server",
            category: "Databases & Analytics",
            aliases: &["postgres", "postgresql", "mysql", "relational"],
            resource_type: Some("Microsoft.DBforPostgreSQL/flexibleServers"),
            body: &postgres,
        },
        Spec {
            slug: "synapse-warehouse",
            name: "Data Warehouse / Fabric",
            category: "Databases & Analytics",
            aliases: &["synapse", "fabric", "warehouse", "analytics", "olap"],
            resource_type: Some("Microsoft.Synapse/workspaces"),
            body: &warehouse,
        },
        Spec {
            slug: "event-hubs",
            name: "Event Hubs / Kafka Stream",
            category: "Databases & Analytics",
            aliases: &["eventhub", "kafka", "streaming", "ingest"],
            resource_type: Some("Microsoft.EventHub/namespaces"),
            body: &stream,
        },
        Spec {
            slug: "storage-accounts",
            name: "Storage Account",
            category: "Storage",
            aliases: &["storage", "sa", "adls"],
            resource_type: Some("Microsoft.Storage/storageAccounts"),
            body: &storage_acc,
        },
        Spec {
            slug: "blob-storage",
            name: "Blob / Object Storage",
            category: "Storage",
            aliases: &["blob", "s3", "object"],
            resource_type: None,
            body: &blob,
        },
        Spec {
            slug: "azure-files",
            name: "Azure Files / NAS Share",
            category: "Storage",
            aliases: &["files", "smb", "nfs", "share"],
            resource_type: None,
            body: &files,
        },
        Spec {
            slug: "managed-disks",
            name: "Managed Disk",
            category: "Storage",
            aliases: &["disk", "ssd", "vhd", "block"],
            resource_type: Some("Microsoft.Compute/disks"),
            body: &disk,
        },
        Spec {
            slug: "api-management",
            name: "API Management (APIM)",
            category: "Integration & AI",
            aliases: &["apim", "api", "gateway", "rest"],
            resource_type: Some("Microsoft.ApiManagement/service"),
            body: &apim,
        },
        Spec {
            slug: "service-bus",
            name: "Service Bus (Queue / Topic)",
            category: "Integration & AI",
            aliases: &["asb", "queue", "topic", "amqp"],
            resource_type: Some("Microsoft.ServiceBus/namespaces"),
            body: &service_bus,
        },
        Spec {
            slug: "event-grid",
            name: "Event Grid / PubSub",
            category: "Integration & AI",
            aliases: &["eventgrid", "pubsub", "webhook", "events"],
            resource_type: Some("Microsoft.EventGrid/topics"),
            body: &event_grid,
        },
        Spec {
            slug: "ai-foundry",
            name: "AI Foundry / OpenAI Service",
            category: "Integration & AI",
            aliases: &["ai", "openai", "llm", "foundry", "ml"],
            resource_type: Some("Microsoft.CognitiveServices/accounts"),
            body: &ai_foundry,
        },
        Spec {
            slug: "key-vault",
            name: "Key Vault / Secrets HSM",
            category: "Security & Identity",
            aliases: &["kv", "keyvault", "secrets", "kms", "hsm"],
            resource_type: Some("Microsoft.KeyVault/vaults"),
            body: &key_vault,
        },
        Spec {
            slug: "entra-id",
            name: "Microsoft Entra ID (IAM)",
            category: "Security & Identity",
            aliases: &["entra", "aad", "identity", "sso", "oauth"],
            resource_type: Some("Microsoft.AAD/domainServices"),
            body: &entra,
        },
        Spec {
            slug: "monitor",
            name: "Monitor & Log Analytics",
            category: "Management & Ops",
            aliases: &["monitor", "logs", "law", "appinsights", "metrics"],
            resource_type: Some("Microsoft.OperationalInsights/workspaces"),
            body: &monitor,
        },
        Spec {
            slug: "azure-policy",
            name: "Governance & Policy",
            category: "Management & Ops",
            aliases: &["policy", "rbac", "compliance", "landing zone"],
            resource_type: None,
            body: &policy,
        },
    ];
    make_pack("cloud-arch", "Cloud & Azure Architecture (MIT)", &specs)
}

fn build_networking_pack() -> IconPack {
    let fw = wrap_svg(
        "#dc2626",
        "#fee2e2",
        r##"<rect x="12" y="16" width="40" height="32" rx="3" fill="#fecaca"/><line x1="12" y1="27" x2="52" y2="27"/><line x1="12" y1="37" x2="52" y2="37"/><line x1="26" y1="16" x2="26" y2="27"/><line x1="38" y1="27" x2="38" y2="37"/><line x1="26" y1="37" x2="26" y2="48"/>"##,
    );
    let agw = wrap_svg(
        "#0284c7",
        "#e0f2fe",
        r##"<rect x="14" y="20" width="14" height="24" rx="3" fill="#bae6fd"/><circle cx="44" cy="20" r="5" fill="#bae6fd"/><circle cx="44" cy="32" r="5" fill="#bae6fd"/><circle cx="44" cy="44" r="5" fill="#bae6fd"/><line x1="28" y1="28" x2="39" y2="20"/><line x1="28" y1="32" x2="39" y2="32"/><line x1="28" y1="36" x2="39" y2="44"/>"##,
    );
    let lb = wrap_svg(
        "#0e7490",
        "#cffafe",
        r##"<polygon points="32,12 52,32 32,52 12,32" fill="#a5f3fc"/><circle cx="32" cy="32" r="5" fill="#0e7490"/>"##,
    );
    let front_door = wrap_svg(
        "#2563eb",
        "#dbeafe",
        r##"<path d="M18 48V20a14 14 0 0 1 28 0v28" fill="#bfdbfe"/><circle cx="39" cy="35" r="2.5" fill="#2563eb"/>"##,
    );
    let vpn = wrap_svg(
        "#0d9488",
        "#ccfbf1",
        r##"<rect x="18" y="28" width="28" height="22" rx="4" fill="#99f6e4"/><path d="M23 28v-6a9 9 0 0 1 18 0v6"/>"##,
    );
    let er = wrap_svg(
        "#7c3aed",
        "#ede9fe",
        r##"<circle cx="18" cy="44" r="6" fill="#ddd6fe"/><circle cx="46" cy="44" r="6" fill="#ddd6fe"/><circle cx="32" cy="18" r="6" fill="#ddd6fe"/><line x1="22" y1="39" x2="29" y2="23"/><line x1="42" y1="39" x2="35" y2="23"/><line x1="24" y1="44" x2="40" y2="44"/>"##,
    );
    let pe = wrap_svg(
        "#059669",
        "#d1fae5",
        r##"<circle cx="20" cy="32" r="7" fill="#a7f3d0"/><circle cx="44" cy="32" r="7" fill="#a7f3d0"/><line x1="27" y1="32" x2="37" y2="32"/>"##,
    );
    let nsg = wrap_svg(
        "#b91c1c",
        "#fee2e2",
        r##"<path d="M32 13l15 6v11c0 10-6.5 17-15 21-8.5-4-15-11-15-21V19l15-6z" fill="#fecaca"/><line x1="25" y1="28" x2="39" y2="28"/><line x1="25" y1="35" x2="39" y2="35"/>"##,
    );
    let dns = wrap_svg(
        "#0369a1",
        "#e0f2fe",
        r##"<circle cx="32" cy="32" r="18" fill="#bae6fd"/><text x="32" y="36" text-anchor="middle" font-family="sans-serif" font-size="11" font-weight="bold" fill="#0369a1" stroke="none">DNS</text>"##,
    );
    let nat = wrap_svg(
        "#0891b2",
        "#cffafe",
        r##"<rect x="20" y="20" width="24" height="24" rx="4" fill="#a5f3fc"/><polyline points="12,32 20,32"/><polyline points="44,32 52,32"/><polyline points="48,27 53,32 48,37"/>"##,
    );
    let bastion = wrap_svg(
        "#475569",
        "#f1f5f9",
        r##"<path d="M18 48V22l6-6v6h8v-6h8v6l6-6v26z" fill="#cbd5e1"/>"##,
    );
    let switch_l2 = wrap_svg(
        "#0f766e",
        "#ccfbf1",
        r##"<rect x="12" y="22" width="40" height="20" rx="3" fill="#99f6e4"/><polyline points="20,28 44,28"/><polyline points="40,25 44,28 40,31"/><polyline points="44,36 20,36"/><polyline points="24,33 20,36 24,39"/>"##,
    );
    let internet = wrap_svg(
        "#2563eb",
        "#dbeafe",
        r##"<circle cx="32" cy="32" r="18" fill="#bfdbfe"/><line x1="14" y1="32" x2="50" y2="32"/><line x1="32" y1="14" x2="32" y2="50"/><ellipse cx="32" cy="32" rx="9" ry="18"/>"##,
    );
    let user = wrap_svg(
        "#334155",
        "#f1f5f9",
        r##"<circle cx="32" cy="23" r="8" fill="#cbd5e1"/><path d="M16 49c0-8.8 7.2-14 16-14s16 5.2 16 14" fill="#cbd5e1"/>"##,
    );
    let onprem = wrap_svg(
        "#475569",
        "#f1f5f9",
        r##"<rect x="14" y="16" width="22" height="34" fill="#cbd5e1"/><rect x="36" y="26" width="14" height="24" fill="#e2e8f0"/><line x1="20" y1="23" x2="30" y2="23"/><line x1="20" y1="30" x2="30" y2="30"/><line x1="20" y1="37" x2="30" y2="37"/>"##,
    );

    let specs = [
        Spec {
            slug: "azure-firewall",
            name: "Firewall / NGFW",
            category: "Networking",
            aliases: &["azfw", "firewall", "ngfw", "nva"],
            resource_type: Some("Microsoft.Network/azureFirewalls"),
            body: &fw,
        },
        Spec {
            slug: "application-gateways",
            name: "Application Gateway (WAF / L7)",
            category: "Networking",
            aliases: &["agw", "appgw", "waf", "l7", "ingress"],
            resource_type: Some("Microsoft.Network/applicationGateways"),
            body: &agw,
        },
        Spec {
            slug: "load-balancers",
            name: "Load Balancer (L4)",
            category: "Networking",
            aliases: &["lb", "alb", "ilb", "slb", "l4"],
            resource_type: Some("Microsoft.Network/loadBalancers"),
            body: &lb,
        },
        Spec {
            slug: "front-door",
            name: "Front Door / Global CDN",
            category: "Networking",
            aliases: &["afd", "frontdoor", "cdn", "edge"],
            resource_type: Some("Microsoft.Cdn/profiles"),
            body: &front_door,
        },
        Spec {
            slug: "vpn-gateway",
            name: "VPN Gateway (S2S / P2S)",
            category: "Hybrid & Edge",
            aliases: &["vpn", "vpngw", "ipsec", "s2s", "p2s"],
            resource_type: Some("Microsoft.Network/virtualNetworkGateways"),
            body: &vpn,
        },
        Spec {
            slug: "expressroute",
            name: "ExpressRoute / Direct Circuit",
            category: "Hybrid & Edge",
            aliases: &["er", "expressroute", "mpls", "circuit"],
            resource_type: Some("Microsoft.Network/expressRouteCircuits"),
            body: &er,
        },
        Spec {
            slug: "private-endpoint",
            name: "Private Endpoint / Link",
            category: "Networking",
            aliases: &["pe", "privatelink", "endpoint"],
            resource_type: Some("Microsoft.Network/privateEndpoints"),
            body: &pe,
        },
        Spec {
            slug: "nsg",
            name: "Network Security Group (NSG)",
            category: "Networking",
            aliases: &["nsg", "acl", "security group"],
            resource_type: Some("Microsoft.Network/networkSecurityGroups"),
            body: &nsg,
        },
        Spec {
            slug: "dns-zone",
            name: "DNS Zone / Traffic Manager",
            category: "Networking",
            aliases: &["dns", "private dns", "gtm", "traffic manager"],
            resource_type: Some("Microsoft.Network/dnsZones"),
            body: &dns,
        },
        Spec {
            slug: "nat-gateway",
            name: "NAT Gateway",
            category: "Networking",
            aliases: &["nat", "snat", "egress"],
            resource_type: Some("Microsoft.Network/natGateways"),
            body: &nat,
        },
        Spec {
            slug: "bastion",
            name: "Azure Bastion / Jump Host",
            category: "Hybrid & Edge",
            aliases: &["bastion", "rdp", "ssh", "jumpbox"],
            resource_type: Some("Microsoft.Network/bastionHosts"),
            body: &bastion,
        },
        Spec {
            slug: "network-switch",
            name: "L2/L3 Switch",
            category: "Hybrid & Edge",
            aliases: &["switch", "lan", "vlan", "tor"],
            resource_type: None,
            body: &switch_l2,
        },
        Spec {
            slug: "internet-wan",
            name: "Public Internet / WAN",
            category: "Hybrid & Edge",
            aliases: &["internet", "wan", "public", "web"],
            resource_type: None,
            body: &internet,
        },
        Spec {
            slug: "user-client",
            name: "External User / Client",
            category: "Hybrid & Edge",
            aliases: &["user", "client", "actor", "browser"],
            resource_type: None,
            body: &user,
        },
        Spec {
            slug: "onprem-datacenter",
            name: "On-Premises Building / DC",
            category: "Hybrid & Edge",
            aliases: &["onprem", "datacenter", "branch", "hq", "corp"],
            resource_type: None,
            body: &onprem,
        },
    ];
    make_pack(
        "networking",
        "Networking & Hybrid Connectivity (MIT)",
        &specs,
    )
}

fn build_diagram_shapes_pack() -> IconPack {
    let rect = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="6" y="12" width="52" height="40" rx="3" fill="#f8fafc" stroke="#334155" stroke-width="2.5"/></svg>"##;
    let rounded = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="6" y="14" width="52" height="36" rx="18" fill="#f1f5f9" stroke="#334155" stroke-width="2.5"/></svg>"##;
    let diamond = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><polygon points="32,6 58,32 32,58 6,32" fill="#fefce8" stroke="#ca8a04" stroke-width="2.5"/></svg>"##;
    let doc = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M12 8h30l10 10v38H12z" fill="#f8fafc" stroke="#475569" stroke-width="2.5"/><polyline points="42,8 42,18 52,18" fill="none" stroke="#475569" stroke-width="2.5"/></svg>"##;
    let note = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="8" y="8" width="48" height="48" rx="4" fill="#fef08a" stroke="#ca8a04" stroke-width="2"/><line x1="16" y1="22" x2="48" y2="22" stroke="#854d0e" stroke-width="2"/><line x1="16" y1="32" x2="48" y2="32" stroke="#854d0e" stroke-width="2"/><line x1="16" y1="42" x2="36" y2="42" stroke="#854d0e" stroke-width="2"/></svg>"##;
    let queue = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M12 18h40c4 0 6 6 6 14s-2 14-6 14H12c-4 0-6-6-6-14s2-14 6-14z" fill="#f3e8ff" stroke="#7e22ce" stroke-width="2.5"/><ellipse cx="52" cy="32" rx="5" ry="14" fill="#e9d5ff" stroke="#7e22ce" stroke-width="2"/></svg>"##;

    let specs = [
        Spec {
            slug: "shape-process",
            name: "Process Box",
            category: "Flowchart & Shapes",
            aliases: &["box", "rectangle", "process", "step"],
            resource_type: None,
            body: rect,
        },
        Spec {
            slug: "shape-terminator",
            name: "Start / End Pill",
            category: "Flowchart & Shapes",
            aliases: &["pill", "start", "end", "rounded"],
            resource_type: None,
            body: rounded,
        },
        Spec {
            slug: "shape-decision",
            name: "Decision Diamond",
            category: "Flowchart & Shapes",
            aliases: &["diamond", "decision", "if", "branch"],
            resource_type: None,
            body: diamond,
        },
        Spec {
            slug: "shape-document",
            name: "Document / Artifact",
            category: "Flowchart & Shapes",
            aliases: &["doc", "file", "spec", "report"],
            resource_type: None,
            body: doc,
        },
        Spec {
            slug: "shape-note",
            name: "Sticky Note / Callout",
            category: "Flowchart & Shapes",
            aliases: &["note", "sticky", "comment", "annotation"],
            resource_type: None,
            body: note,
        },
        Spec {
            slug: "shape-queue",
            name: "FIFO Queue / Buffer",
            category: "Flowchart & Shapes",
            aliases: &["queue", "fifo", "buffer", "pipe"],
            resource_type: None,
            body: queue,
        },
    ];
    make_pack("shapes", "Flowchart & Diagram Shapes (MIT)", &specs)
}
