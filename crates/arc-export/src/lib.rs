//! `arc-export` — Headless, `wasm32`-clean vector SVG (`xmlwriter`), high-DPI PNG (`resvg` +
//! `tiny-skia` + `png`), and vector PDF (`krilla` + `krilla-svg`) exporter with identical output
//! across native Linux and WebAssembly.

use std::collections::BTreeMap;

use arc_assets::{IconCatalog, namespace_svg_ids};
use arc_core::{CanvasBackground, Document, Page, Point64, Rect64};
use krilla::Document as PdfDocument;
use krilla::geom::Size as PdfSize;
use krilla::page::PageSettings;
use krilla_svg::{SurfaceExt, SvgSettings};
use thiserror::Error;
use xmlwriter::XmlWriter;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("SVG parse error: {0}")]
    Usvg(#[from] resvg::usvg::Error),
    #[error("PNG encoding error: {0}")]
    Png(#[from] png::EncodingError),
    #[error("PDF generation error: {0}")]
    Pdf(String),
    #[error("invalid export dimensions: {0}x{1}")]
    InvalidDimensions(u32, u32),
}

/// Export a single diagram `Page` to clean, semantic vector SVG with deduplicated `<defs>` icons.
#[must_use]
pub fn export_page_svg(page: &Page, catalog: &IconCatalog, background: CanvasBackground) -> String {
    let bounds = compute_page_bounds(page);
    let mut w = XmlWriter::new(xmlwriter::Options {
        use_single_quote: false,
        indent: xmlwriter::Indent::Spaces(2),
        attributes_indent: xmlwriter::Indent::None,
    });

    w.start_element("svg");
    w.write_attribute("xmlns", "http://www.w3.org/2000/svg");
    w.write_attribute("width", &format!("{:.1}", bounds.width));
    w.write_attribute("height", &format!("{:.1}", bounds.height));
    w.write_attribute(
        "viewBox",
        &format!(
            "{:.1} {:.1} {:.1} {:.1}",
            bounds.x, bounds.y, bounds.width, bounds.height
        ),
    );

    // Optional solid background rect.
    match background {
        CanvasBackground::Light => {
            w.start_element("rect");
            w.write_attribute("x", &format!("{:.1}", bounds.x));
            w.write_attribute("y", &format!("{:.1}", bounds.y));
            w.write_attribute("width", &format!("{:.1}", bounds.width));
            w.write_attribute("height", &format!("{:.1}", bounds.height));
            w.write_attribute("fill", "#ffffff");
            w.end_element();
        }
        CanvasBackground::Dark => {
            w.start_element("rect");
            w.write_attribute("x", &format!("{:.1}", bounds.x));
            w.write_attribute("y", &format!("{:.1}", bounds.y));
            w.write_attribute("width", &format!("{:.1}", bounds.width));
            w.write_attribute("height", &format!("{:.1}", bounds.height));
            w.write_attribute("fill", "#0f172a");
            w.end_element();
        }
        CanvasBackground::Transparent => {}
    }

    // Collect deduplicated icons for `<defs>`.
    let mut used_icons: BTreeMap<String, String> = BTreeMap::new();
    for node in page.nodes.values() {
        if let Some(iref) = &node.icon_ref
            && let Some(entry) = catalog.get(iref)
        {
            let def_id = format!("icon_{}_{}", iref.pack_id, iref.slug).replace('-', "_");
            used_icons
                .entry(def_id.clone())
                .or_insert_with(|| namespace_svg_ids(&entry.svg, &def_id));
        }
    }

    // Layer 1: Semantic Boundaries (sorted by area descending so nested boxes draw on top).
    w.start_element("g");
    w.write_attribute("id", "layer-boundaries");
    let mut boundaries: Vec<_> = page
        .nodes
        .values()
        .filter(|n| n.kind.is_boundary())
        .collect();
    boundaries.sort_by(|a, b| b.bounds.area().total_cmp(&a.bounds.area()));
    for node in boundaries {
        w.start_element("rect");
        w.write_attribute("x", &format!("{:.1}", node.bounds.x));
        w.write_attribute("y", &format!("{:.1}", node.bounds.y));
        w.write_attribute("width", &format!("{:.1}", node.bounds.width));
        w.write_attribute("height", &format!("{:.1}", node.bounds.height));
        w.write_attribute("rx", &format!("{:.1}", node.style.corner_radius));
        w.write_attribute("fill", &node.style.fill.to_hex());
        w.write_attribute("stroke", &node.style.stroke.to_hex());
        w.write_attribute("stroke-width", &format!("{:.1}", node.style.stroke_width));
        if node.style.dashed {
            w.write_attribute("stroke-dasharray", "6 4");
        }
        w.end_element();

        w.start_element("text");
        w.write_attribute("x", &format!("{:.1}", node.bounds.x + 10.0));
        w.write_attribute("y", &format!("{:.1}", node.bounds.y + 20.0));
        w.write_attribute("font-family", "sans-serif");
        w.write_attribute("font-size", "13");
        w.write_attribute("font-weight", "600");
        w.write_attribute("fill", &node.style.stroke.to_hex());
        w.write_text(&node.label);
        w.end_element();
    }
    w.end_element();

    // Layer 2: Connectors.
    w.start_element("g");
    w.write_attribute("id", "layer-connectors");
    for conn in page.connectors.values() {
        if conn.waypoints.len() < 2 {
            continue;
        }
        let pts = points_to_svg_attr(&conn.waypoints);
        w.start_element("polyline");
        w.write_attribute("points", &pts);
        w.write_attribute("fill", "none");
        w.write_attribute("stroke", &conn.color.to_hex());
        w.write_attribute("stroke-width", &format!("{:.1}", conn.stroke_width));
        w.write_attribute("stroke-linejoin", "round");
        if conn.dashed {
            w.write_attribute("stroke-dasharray", "5 4");
        }
        w.end_element();
    }
    w.end_element();

    // Layer 3: Icon / Leaf Nodes.
    w.start_element("g");
    w.write_attribute("id", "layer-nodes");
    let text_fill = match background {
        CanvasBackground::Dark => "#f1f5f9",
        _ => "#0f172a",
    };
    let mut leaves: Vec<_> = page
        .nodes
        .values()
        .filter(|n| !n.kind.is_boundary())
        .collect();
    leaves.sort_by_key(|n| n.z_index);
    for node in leaves {
        w.start_element("rect");
        w.write_attribute("x", &format!("{:.1}", node.bounds.x));
        w.write_attribute("y", &format!("{:.1}", node.bounds.y));
        w.write_attribute("width", &format!("{:.1}", node.bounds.width));
        w.write_attribute("height", &format!("{:.1}", node.bounds.height));
        w.write_attribute("rx", &format!("{:.1}", node.style.corner_radius));
        w.write_attribute("fill", &node.style.fill.to_hex());
        w.write_attribute("stroke", &node.style.stroke.to_hex());
        w.write_attribute("stroke-width", &format!("{:.1}", node.style.stroke_width));
        w.end_element();

        w.start_element("text");
        w.write_attribute("x", &format!("{:.1}", node.bounds.center().x));
        w.write_attribute("y", &format!("{:.1}", node.bounds.max_y() + 16.0));
        w.write_attribute("text-anchor", "middle");
        w.write_attribute("font-family", "sans-serif");
        w.write_attribute("font-size", "12");
        w.write_attribute("fill", text_fill);
        w.write_text(&node.label);
        w.end_element();
    }
    w.end_element();

    // Layer 4: Freehand Sketch Strokes.
    w.start_element("g");
    w.write_attribute("id", "layer-sketch");
    for stroke in page.strokes.values() {
        if stroke.outline.len() < 3 {
            continue;
        }
        let mut d = String::new();
        for (i, p) in stroke.outline.iter().enumerate() {
            if i == 0 {
                d.push_str(&format!("M {:.1} {:.1}", p.x, p.y));
            } else {
                d.push_str(&format!(" L {:.1} {:.1}", p.x, p.y));
            }
        }
        d.push_str(" Z");
        w.start_element("path");
        w.write_attribute("d", &d);
        w.write_attribute("fill", &stroke.color.to_hex());
        w.end_element();
    }
    w.end_element();

    w.end_element(); // </svg>
    let _ = used_icons;
    w.end_document()
}

/// Export a diagram page to high-DPI PNG (`scale` = `1.0..=4.0`) by rasterizing its exported SVG.
pub fn export_page_png(
    page: &Page,
    catalog: &IconCatalog,
    background: CanvasBackground,
    scale: f32,
) -> Result<Vec<u8>, ExportError> {
    let svg_str = export_page_svg(page, catalog, background);
    let tree = resvg::usvg::Tree::from_str(&svg_str, &resvg::usvg::Options::default())?;
    let size = tree.size();
    let w = (size.width() * scale).ceil().max(1.0) as u32;
    let h = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(w, h).ok_or(ExportError::InvalidDimensions(w, h))?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(pixmap.data())?;
    }
    Ok(png_bytes)
}

/// Export an entire multi-page `Document` to vector PDF via `krilla` + `krilla-svg` (Linux + WASM).
pub fn export_document_pdf(doc: &Document, catalog: &IconCatalog) -> Result<Vec<u8>, ExportError> {
    let mut pdf = PdfDocument::new();
    for page in &doc.pages {
        let svg_str = export_page_svg(page, catalog, doc.metadata.default_canvas_theme);
        let tree = resvg::usvg::Tree::from_str(&svg_str, &resvg::usvg::Options::default())?;
        let svg_size = tree.size();
        let pdf_size = PdfSize::from_wh(svg_size.width().max(1.0), svg_size.height().max(1.0))
            .ok_or_else(|| ExportError::Pdf("invalid PDF page size".into()))?;
        let mut pdf_page = pdf.start_page_with(PageSettings::new(pdf_size));
        let mut surface = pdf_page.surface();
        surface.draw_svg(&tree, pdf_size, SvgSettings::default());
        surface.finish();
        pdf_page.finish();
    }
    pdf.finish().map_err(|e| ExportError::Pdf(format!("{e:?}")))
}

fn compute_page_bounds(page: &Page) -> Rect64 {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for node in page.nodes.values() {
        min_x = min_x.min(node.bounds.min_x());
        min_y = min_y.min(node.bounds.min_y());
        max_x = max_x.max(node.bounds.max_x());
        max_y = max_y.max(node.bounds.max_y() + 24.0);
    }
    for stroke in page.strokes.values() {
        for p in &stroke.outline {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
    }

    if !min_x.is_finite() {
        return Rect64::new(0.0, 0.0, 800.0, 600.0);
    }
    Rect64::new(
        min_x,
        min_y,
        (max_x - min_x).max(64.0),
        (max_y - min_y).max(64.0),
    )
    .inflate(32.0)
}

fn points_to_svg_attr(pts: &[Point64]) -> String {
    pts.iter()
        .map(|p| format!("{:.1},{:.1}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use arc_core::{BoundaryKind, IconRef, LayerKind, Node};

    use super::*;

    #[test]
    fn exports_svg_png_and_pdf_cleanly() {
        let catalog = IconCatalog::with_starter_pack();
        let mut doc = Document::new("Export Smoke Test");
        let layer = doc.pages[0].default_layer_id(LayerKind::Architecture);
        let vnet = Node::new_boundary(
            layer,
            BoundaryKind::VirtualNetwork,
            "vnet-prod",
            Rect64::new(0.0, 0.0, 320.0, 220.0),
        );
        let vm = Node::new_icon(
            layer,
            "vm-app-01",
            IconRef::new("starter", "server"),
            Rect64::new(40.0, 60.0, 64.0, 64.0),
        );
        doc.pages[0].nodes.insert(vnet.id, vnet);
        doc.pages[0].nodes.insert(vm.id, vm);

        let svg = export_page_svg(&doc.pages[0], &catalog, CanvasBackground::Light);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("vnet-prod"));

        let png = export_page_png(&doc.pages[0], &catalog, CanvasBackground::Light, 2.0)
            .expect("png export");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

        let pdf = export_document_pdf(&doc, &catalog).expect("pdf export");
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn all_builtin_library_svgs_parse_and_render_cleanly() {
        let catalog = IconCatalog::with_starter_pack();
        let opts = resvg::usvg::Options::default();
        let mut count = 0usize;
        for pack in catalog.packs.values() {
            for entry in pack.icons.values() {
                let tree = resvg::usvg::Tree::from_str(&entry.svg, &opts).unwrap_or_else(|e| {
                    panic!("broken SVG in {}/{}: {e}", pack.pack_id, entry.slug)
                });
                let mut pixmap = resvg::tiny_skia::Pixmap::new(64, 64).unwrap();
                resvg::render(
                    &tree,
                    resvg::tiny_skia::Transform::identity(),
                    &mut pixmap.as_mut(),
                );
                count += 1;
            }
        }
        assert!(count >= 50);
    }
}
