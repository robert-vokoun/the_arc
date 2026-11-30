use arc_core::{FreehandTool, Point64, StrokeSample};
use kurbo::{BezPath, Point};
use perfect_freehand::{InputPoint, StrokeOptions, get_stroke};

/// Drop consecutive pointer samples closer than `min_distance` (jitter filter).
#[must_use]
pub fn filter_jitter(samples: &[StrokeSample], min_distance: f64) -> Vec<StrokeSample> {
    let mut out: Vec<StrokeSample> = Vec::with_capacity(samples.len());
    for &sample in samples {
        if let Some(last) = out.last() {
            let p_last = Point64::new(last.x, last.y);
            let p_curr = Point64::new(sample.x, sample.y);
            if p_last.distance(p_curr) < min_distance {
                continue;
            }
        }
        out.push(sample);
    }
    out
}

/// Ramer–Douglas–Peucker polyline simplification for compact `.arc.json` storage.
#[must_use]
pub fn simplify_points(points: &[Point64], epsilon: f64) -> Vec<Point64> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    rdp_recurse(points, 0, points.len() - 1, epsilon, &mut keep);
    points
        .iter()
        .zip(keep)
        .filter_map(|(&p, k)| k.then_some(p))
        .collect()
}

fn rdp_recurse(points: &[Point64], start: usize, end: usize, epsilon: f64, keep: &mut [bool]) {
    if end <= start + 1 {
        return;
    }
    let a = points[start];
    let b = points[end];
    let mut max_dist = -1.0_f64;
    let mut max_idx = start;
    for (idx, &p) in points.iter().enumerate().take(end).skip(start + 1) {
        let d = perp_distance(p, a, b);
        if d > max_dist {
            max_dist = d;
            max_idx = idx;
        }
    }
    if max_dist > epsilon {
        keep[max_idx] = true;
        rdp_recurse(points, start, max_idx, epsilon, keep);
        rdp_recurse(points, max_idx, end, epsilon, keep);
    }
}

fn perp_distance(p: Point64, a: Point64, b: Point64) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let denom = (dx * dx + dy * dy).sqrt();
    if denom <= 1e-12 {
        return p.distance(a);
    }
    ((dy * p.x - dx * p.y + b.x * a.y - b.y * a.x).abs()) / denom
}

/// Generate a smooth variable-width ink outline polygon using `perfect_freehand`.
/// Uses real `PointerEvent` pressure when available on Web, and falls back to
/// velocity-simulated pressure on Linux (`winit 0.30.x`).
#[must_use]
pub fn build_stroke_outline(
    samples: &[StrokeSample],
    tool: FreehandTool,
    base_width: f32,
) -> Vec<Point64> {
    if samples.is_empty() {
        return Vec::new();
    }
    let has_real_pressure = samples
        .iter()
        .any(|s| matches!(s.pressure, Some(p) if p > 0.0 && (p - 1.0).abs() > 0.01));

    let input: Vec<InputPoint> = samples
        .iter()
        .map(|s| InputPoint::Array([s.x, s.y], s.pressure.map(f64::from)))
        .collect();

    let (thinning, smoothing, streamline) = match tool {
        FreehandTool::Pen => (0.55, 0.55, 0.5),
        FreehandTool::Highlighter => (0.0, 0.4, 0.45),
        FreehandTool::Arrow => (0.35, 0.6, 0.55),
    };

    let options = StrokeOptions {
        size: Some(f64::from(base_width.max(1.0))),
        thinning: Some(thinning),
        smoothing: Some(smoothing),
        streamline: Some(streamline),
        simulate_pressure: Some(!has_real_pressure),
        ..StrokeOptions::default()
    };

    let raw_outline = get_stroke(&input, &options);
    let outline: Vec<Point64> = raw_outline
        .into_iter()
        .map(|p| Point64::new(p[0], p[1]))
        .collect();
    simplify_points(&outline, 0.35)
}

/// Convert an outline polygon into a `kurbo::BezPath` for vector export or geometric queries.
#[must_use]
pub fn outline_to_bez_path(outline: &[Point64]) -> BezPath {
    let mut path = BezPath::new();
    let Some(first) = outline.first() else {
        return path;
    };
    path.move_to(Point::new(first.x, first.y));
    for p in &outline[1..] {
        path.line_to(Point::new(p.x, p.y));
    }
    path.close_path();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freehand_outline_generates_closed_ink_polygon() {
        let samples: Vec<StrokeSample> = (0..12)
            .map(|i| StrokeSample {
                x: f64::from(i) * 10.0,
                y: (f64::from(i) * 0.4).sin() * 20.0,
                pressure: None,
            })
            .collect();
        let outline = build_stroke_outline(&samples, FreehandTool::Pen, 6.0);
        assert!(outline.len() >= 8);
        let bez = outline_to_bez_path(&outline);
        assert!(!bez.elements().is_empty());
    }
}
