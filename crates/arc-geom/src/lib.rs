//! `arc-geom` — Headless, `wasm32`-clean camera transforms, `rstar` R*-tree spatial index,
//! grid + smart alignment snapping, and variable-width freehand ink processing.

pub mod camera;
pub mod freehand;
pub mod resize;
pub mod snap;
pub mod spatial;

pub use camera::Camera;
pub use freehand::{build_stroke_outline, filter_jitter, simplify_points};
pub use resize::{
    ResizeHandle, ResizeSnapOptions, apply_resize, apply_resize_smooth, hit_test_resize_handle,
};
pub use snap::{GuideLine, GuideOrientation, SnapResult, snap_bounds, snap_point_to_grid};
pub use spatial::{HitTarget, SpatialIndex};
