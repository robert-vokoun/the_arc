use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Current `.arc.json` schema version.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("unsupported document schema version {found} (supported <= {supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("page not found: {0}")]
    PageNotFound(PageId),
    #[error("node not found: {0}")]
    NodeNotFound(NodeId),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

macro_rules! define_id {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            #[must_use]
            pub fn new() -> Self {
                #[cfg(feature = "uuid-gen")]
                {
                    Self(Uuid::now_v7())
                }
                #[cfg(not(feature = "uuid-gen"))]
                {
                    use std::sync::atomic::{AtomicU64, Ordering};
                    static COUNTER: AtomicU64 = AtomicU64::new(1);
                    Self(Uuid::from_u128(u128::from(
                        COUNTER.fetch_add(1, Ordering::Relaxed),
                    )))
                }
            }

            #[must_use]
            pub fn from_u128(v: u128) -> Self {
                Self(Uuid::from_u128(v))
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

define_id!(PageId);
define_id!(LayerId);
define_id!(NodeId);
define_id!(EdgeId);
define_id!(StrokeId);

/// World-space 2D point (`f64`, top-left origin, Y-down).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Point64 {
    pub x: f64,
    pub y: f64,
}

impl Point64 {
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

/// Axis-aligned world-space rectangle (`f64`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Rect64 {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect64 {
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub fn min_x(self) -> f64 {
        self.x
    }

    #[must_use]
    pub fn min_y(self) -> f64 {
        self.y
    }

    #[must_use]
    pub fn max_x(self) -> f64 {
        self.x + self.width
    }

    #[must_use]
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }

    #[must_use]
    pub fn center(self) -> Point64 {
        Point64::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    #[must_use]
    pub fn contains_point(self, p: Point64) -> bool {
        p.x >= self.x && p.x <= self.max_x() && p.y >= self.y && p.y <= self.max_y()
    }

    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.x <= other.max_x()
            && self.max_x() >= other.x
            && self.y <= other.max_y()
            && self.max_y() >= other.y
    }

    #[must_use]
    pub fn area(self) -> f64 {
        self.width.max(0.0) * self.height.max(0.0)
    }

    #[must_use]
    pub fn translate(self, dx: f64, dy: f64) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    #[must_use]
    pub fn inflate(self, pad: f64) -> Self {
        Self::new(
            self.x - pad,
            self.y - pad,
            self.width + pad * 2.0,
            self.height + pad * 2.0,
        )
    }
}

/// RGBA color stored as sRGB 8-bit channels for deterministic serialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255, 255);
    pub const BLACK: Self = Self::new(15, 23, 42, 255);
    pub const AZURE_BLUE: Self = Self::new(0, 120, 212, 255);
    pub const SLATE_BORDER: Self = Self::new(100, 116, 139, 255);

    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CanvasBackground {
    #[default]
    Light,
    Dark,
    Transparent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackRequirement {
    pub pack_id: String,
    pub min_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub title: String,
    pub author: Option<String>,
    pub default_canvas_theme: CanvasBackground,
    pub required_packs: Vec<PackRequirement>,
}

impl Default for DocumentMetadata {
    fn default() -> Self {
        Self {
            title: "Untitled Architecture".to_string(),
            author: None,
            default_canvas_theme: CanvasBackground::Light,
            required_packs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GridConfig {
    pub spacing: f64,
    pub visible: bool,
    pub snap_enabled: bool,
    pub smart_guides_enabled: bool,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            spacing: 16.0,
            visible: true,
            snap_enabled: true,
            smart_guides_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageGuide {
    A4Landscape,
    A4Portrait,
    LetterLandscape,
    Slide16x9,
}

impl PageGuide {
    #[must_use]
    pub const fn dimensions(self) -> (f64, f64) {
        match self {
            Self::A4Landscape => (1123.0, 794.0),
            Self::A4Portrait => (794.0, 1123.0),
            Self::LetterLandscape => (1056.0, 816.0),
            Self::Slide16x9 => (1280.0, 720.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    Architecture,
    Sketch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoundaryKind {
    ManagementGroup,
    Subscription,
    ResourceGroup,
    VirtualNetwork,
    Subnet,
    AvailabilityZone,
    Region,
    OnPremises,
    GenericGroup,
}

impl BoundaryKind {
    #[must_use]
    pub const fn default_stroke(self) -> ColorRgba {
        match self {
            Self::ManagementGroup => ColorRgba::new(107, 70, 193, 255),
            Self::Subscription => ColorRgba::new(0, 120, 212, 255),
            Self::ResourceGroup => ColorRgba::new(14, 116, 144, 255),
            Self::VirtualNetwork => ColorRgba::new(2, 132, 199, 255),
            Self::Subnet => ColorRgba::new(16, 185, 129, 255),
            Self::AvailabilityZone => ColorRgba::new(217, 119, 6, 255),
            Self::Region => ColorRgba::new(71, 85, 105, 255),
            Self::OnPremises => ColorRgba::new(100, 116, 139, 255),
            Self::GenericGroup => ColorRgba::new(148, 163, 184, 255),
        }
    }

    #[must_use]
    pub const fn default_fill(self) -> ColorRgba {
        let s = self.default_stroke();
        ColorRgba::new(s.r, s.g, s.b, 18)
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::ManagementGroup => "Management Group",
            Self::Subscription => "Subscription",
            Self::ResourceGroup => "Resource Group",
            Self::VirtualNetwork => "Virtual Network",
            Self::Subnet => "Subnet",
            Self::AvailabilityZone => "Availability Zone",
            Self::Region => "Azure Region",
            Self::OnPremises => "On-Premises",
            Self::GenericGroup => "Group",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    Rectangle,
    RoundedRect,
    Ellipse,
    Diamond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    IconNode,
    Boundary(BoundaryKind),
    Shape(ShapeKind),
    TextNote,
}

impl NodeKind {
    #[must_use]
    pub const fn is_boundary(self) -> bool {
        matches!(self, Self::Boundary(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IconRef {
    pub pack_id: String,
    pub slug: String,
}

impl IconRef {
    #[must_use]
    pub fn new(pack_id: impl Into<String>, slug: impl Into<String>) -> Self {
        Self {
            pack_id: pack_id.into(),
            slug: slug.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeStyle {
    pub fill: ColorRgba,
    pub stroke: ColorRgba,
    pub stroke_width: f32,
    pub dashed: bool,
    pub corner_radius: f32,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            fill: ColorRgba::WHITE,
            stroke: ColorRgba::AZURE_BLUE,
            stroke_width: 1.5,
            dashed: false,
            corner_radius: 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortSide {
    North,
    South,
    East,
    West,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortSpec {
    pub id: String,
    pub side: PortSide,
    /// Normalized offset `[0.0..=1.0]` along the port side.
    pub offset: f64,
}

impl PortSpec {
    #[must_use]
    pub fn cardinal_four() -> Vec<Self> {
        vec![
            Self {
                id: "n".into(),
                side: PortSide::North,
                offset: 0.5,
            },
            Self {
                id: "s".into(),
                side: PortSide::South,
                offset: 0.5,
            },
            Self {
                id: "e".into(),
                side: PortSide::East,
                offset: 0.5,
            },
            Self {
                id: "w".into(),
                side: PortSide::West,
                offset: 0.5,
            },
        ]
    }

    #[must_use]
    pub fn world_position(&self, bounds: Rect64) -> Point64 {
        let t = self.offset.clamp(0.0, 1.0);
        match self.side {
            PortSide::North => Point64::new(bounds.x + bounds.width * t, bounds.y),
            PortSide::South => Point64::new(bounds.x + bounds.width * t, bounds.max_y()),
            PortSide::East => Point64::new(bounds.max_x(), bounds.y + bounds.height * t),
            PortSide::West => Point64::new(bounds.x, bounds.y + bounds.height * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SyncStatus {
    #[default]
    Manual,
    Synced,
    OrphanedInIac,
}

/// Semantic Azure / IaC metadata enabling deterministic diff/re-import without losing manual layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceMetadata {
    pub external_key: String,
    pub provider: String,
    pub resource_type: String,
    pub region: Option<String>,
    pub sku: Option<String>,
    pub cidr: Option<String>,
    pub tags: BTreeMap<String, String>,
    pub properties: BTreeMap<String, serde_json::Value>,
    pub sync_status: SyncStatus,
}

impl ResourceMetadata {
    #[must_use]
    pub fn azure(external_key: impl Into<String>, resource_type: impl Into<String>) -> Self {
        Self {
            external_key: external_key.into(),
            provider: "azure".to_string(),
            resource_type: resource_type.into(),
            region: None,
            sku: None,
            cidr: None,
            tags: BTreeMap::new(),
            properties: BTreeMap::new(),
            sync_status: SyncStatus::Synced,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub bounds: Rect64,
    pub z_index: i32,
    pub layer_id: LayerId,
    pub icon_ref: Option<IconRef>,
    pub label: String,
    pub style: NodeStyle,
    pub ports: Vec<PortSpec>,
    pub semantic: Option<ResourceMetadata>,
    pub position_locked: bool,
}

impl Node {
    #[must_use]
    pub fn new_icon(
        layer_id: LayerId,
        label: impl Into<String>,
        icon_ref: IconRef,
        bounds: Rect64,
    ) -> Self {
        Self {
            id: NodeId::new(),
            kind: NodeKind::IconNode,
            parent: None,
            bounds,
            z_index: 10,
            layer_id,
            icon_ref: Some(icon_ref),
            label: label.into(),
            style: NodeStyle::default(),
            ports: PortSpec::cardinal_four(),
            semantic: None,
            position_locked: false,
        }
    }

    #[must_use]
    pub fn new_boundary(
        layer_id: LayerId,
        kind: BoundaryKind,
        label: impl Into<String>,
        bounds: Rect64,
    ) -> Self {
        Self {
            id: NodeId::new(),
            kind: NodeKind::Boundary(kind),
            parent: None,
            bounds,
            z_index: 0,
            layer_id,
            icon_ref: None,
            label: label.into(),
            style: NodeStyle {
                fill: kind.default_fill(),
                stroke: kind.default_stroke(),
                stroke_width: 2.0,
                dashed: matches!(kind, BoundaryKind::ResourceGroup | BoundaryKind::Subnet),
                corner_radius: 8.0,
            },
            ports: PortSpec::cardinal_four(),
            semantic: None,
            position_locked: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ConnectorRouting {
    #[default]
    Orthogonal,
    Straight,
    Curved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectorAnchor {
    pub node_id: NodeId,
    pub port_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub id: EdgeId,
    pub layer_id: LayerId,
    pub source: ConnectorAnchor,
    pub target: ConnectorAnchor,
    pub routing: ConnectorRouting,
    pub waypoints: Vec<Point64>,
    pub label: Option<String>,
    pub color: ColorRgba,
    pub stroke_width: f32,
    pub dashed: bool,
    pub arrow_end: bool,
    pub arrow_start: bool,
}

impl Connector {
    #[must_use]
    pub fn new(layer_id: LayerId, source: NodeId, target: NodeId) -> Self {
        Self {
            id: EdgeId::new(),
            layer_id,
            source: ConnectorAnchor {
                node_id: source,
                port_id: None,
            },
            target: ConnectorAnchor {
                node_id: target,
                port_id: None,
            },
            routing: ConnectorRouting::Orthogonal,
            waypoints: Vec::new(),
            label: None,
            color: ColorRgba::SLATE_BORDER,
            stroke_width: 2.0,
            dashed: false,
            arrow_end: true,
            arrow_start: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreehandTool {
    Pen,
    Highlighter,
    Arrow,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrokeSample {
    pub x: f64,
    pub y: f64,
    /// Normalized pressure `0.0..=1.0` (`None` triggers velocity-simulated pressure).
    pub pressure: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreehandStroke {
    pub id: StrokeId,
    pub layer_id: LayerId,
    pub tool: FreehandTool,
    pub color: ColorRgba,
    pub base_width: f32,
    pub samples: Vec<StrokeSample>,
    /// Pre-computed outline polygon or simplified polyline for fast rendering and SVG export.
    pub outline: Vec<Point64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: PageId,
    pub name: String,
    pub grid: GridConfig,
    pub page_guide: Option<PageGuide>,
    pub layers: Vec<Layer>,
    pub nodes: BTreeMap<NodeId, Node>,
    pub connectors: BTreeMap<EdgeId, Connector>,
    pub strokes: BTreeMap<StrokeId, FreehandStroke>,
}

impl Page {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        let arch_layer = Layer {
            id: LayerId::new(),
            name: "Architecture".to_string(),
            kind: LayerKind::Architecture,
            visible: true,
            locked: false,
        };
        let sketch_layer = Layer {
            id: LayerId::new(),
            name: "Sketch & Annotations".to_string(),
            kind: LayerKind::Sketch,
            visible: true,
            locked: false,
        };
        Self {
            id: PageId::new(),
            name: name.into(),
            grid: GridConfig::default(),
            page_guide: Some(PageGuide::Slide16x9),
            layers: vec![arch_layer, sketch_layer],
            nodes: BTreeMap::new(),
            connectors: BTreeMap::new(),
            strokes: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn default_layer_id(&self, kind: LayerKind) -> LayerId {
        self.layers
            .iter()
            .find(|l| l.kind == kind)
            .or_else(|| self.layers.first())
            .map(|l| l.id)
            .unwrap_or_default()
    }

    /// Collect all ancestor boundary IDs of a node (for boundary-aware routing exemptions).
    #[must_use]
    pub fn ancestor_ids(&self, mut node_id: NodeId) -> Vec<NodeId> {
        let mut ancestors = Vec::new();
        let mut guard = 0;
        while let Some(parent_id) = self.nodes.get(&node_id).and_then(|n| n.parent) {
            if ancestors.contains(&parent_id) || guard > 64 {
                break;
            }
            ancestors.push(parent_id);
            node_id = parent_id;
            guard += 1;
        }
        ancestors
    }

    /// Collect all descendant node IDs of a boundary (for atomic subtree drag translation).
    #[must_use]
    pub fn descendant_ids(&self, root_id: NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut stack = vec![root_id];
        while let Some(curr) = stack.pop() {
            for node in self.nodes.values() {
                if node.parent == Some(curr) && !result.contains(&node.id) {
                    result.push(node.id);
                    stack.push(node.id);
                }
            }
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub schema_version: u32,
    pub metadata: DocumentMetadata,
    pub pages: Vec<Page>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new("Untitled Azure Architecture")
    }
}

impl Document {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            metadata: DocumentMetadata {
                title: title.into(),
                ..DocumentMetadata::default()
            },
            pages: vec![Page::new("Page 1")],
        }
    }

    /// Serialize to deterministic, pretty-printed `.arc.json` suitable for Git diffs.
    pub fn to_json_pretty(&self) -> Result<String, CoreError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserialize from `.arc.json` with schema version validation.
    pub fn from_json_str(raw: &str) -> Result<Self, CoreError> {
        let doc: Self = serde_json::from_str(raw)?;
        if doc.schema_version > CURRENT_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                found: doc.schema_version,
                supported: CURRENT_SCHEMA_VERSION,
            });
        }
        Ok(doc)
    }

    pub fn page(&self, page_id: PageId) -> Result<&Page, CoreError> {
        self.pages
            .iter()
            .find(|p| p.id == page_id)
            .ok_or(CoreError::PageNotFound(page_id))
    }

    pub fn page_mut(&mut self, page_id: PageId) -> Result<&mut Page, CoreError> {
        self.pages
            .iter_mut()
            .find(|p| p.id == page_id)
            .ok_or(CoreError::PageNotFound(page_id))
    }
}
