use arc_core::{Point64, Rect64};

/// Infinite-canvas camera storing world-space pan offset and zoom scalar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// World coordinate currently mapped to the top-left of the canvas viewport.
    pub pan: Point64,
    /// Zoom factor (`0.1..=8.0`, where `1.0` = 100%).
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Point64::new(-60.0, -40.0),
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub const MIN_ZOOM: f64 = 0.1;
    pub const MAX_ZOOM: f64 = 8.0;

    #[must_use]
    pub fn world_to_screen(self, world: Point64, viewport_origin: Point64) -> Point64 {
        Point64::new(
            (world.x - self.pan.x) * self.zoom + viewport_origin.x,
            (world.y - self.pan.y) * self.zoom + viewport_origin.y,
        )
    }

    #[must_use]
    pub fn screen_to_world(self, screen: Point64, viewport_origin: Point64) -> Point64 {
        Point64::new(
            (screen.x - viewport_origin.x) / self.zoom + self.pan.x,
            (screen.y - viewport_origin.y) / self.zoom + self.pan.y,
        )
    }

    #[must_use]
    pub fn world_rect_to_screen(self, rect: Rect64, viewport_origin: Point64) -> Rect64 {
        let tl = self.world_to_screen(Point64::new(rect.x, rect.y), viewport_origin);
        Rect64::new(tl.x, tl.y, rect.width * self.zoom, rect.height * self.zoom)
    }

    #[must_use]
    pub fn visible_world_rect(self, viewport_size: Point64) -> Rect64 {
        Rect64::new(
            self.pan.x,
            self.pan.y,
            viewport_size.x / self.zoom,
            viewport_size.y / self.zoom,
        )
    }

    /// Zoom smoothly while keeping `cursor_screen` pinned to the same world point.
    pub fn zoom_around(&mut self, factor: f64, cursor_screen: Point64, viewport_origin: Point64) {
        let before = self.screen_to_world(cursor_screen, viewport_origin);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let after = self.screen_to_world(cursor_screen, viewport_origin);
        self.pan.x += before.x - after.x;
        self.pan.y += before.y - after.y;
    }

    pub fn pan_by_screen_delta(&mut self, dx: f64, dy: f64) {
        self.pan.x -= dx / self.zoom;
        self.pan.y -= dy / self.zoom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_around_keeps_world_anchor_stable() {
        let mut cam = Camera::default();
        let origin = Point64::new(200.0, 50.0);
        let cursor = Point64::new(520.0, 310.0);
        let world_before = cam.screen_to_world(cursor, origin);
        cam.zoom_around(1.5, cursor, origin);
        let world_after = cam.screen_to_world(cursor, origin);
        assert!((world_before.x - world_after.x).abs() < 1e-9);
        assert!((world_before.y - world_after.y).abs() < 1e-9);
    }
}
