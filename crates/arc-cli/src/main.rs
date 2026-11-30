//! `arc-cli` — Standalone Linux CLI micro-app for BYOI icon pack compilation/auditing,
//! headless SVG/PNG/PDF rendering, and add-on inspection.

use std::fs;
use std::path::PathBuf;

use arc_assets::IconCatalog;
use arc_core::Document;
use arc_export::{export_document_pdf, export_page_png, export_page_svg};
use arc_plugin_host::NativePluginHost;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "arc-cli", version, about = "The Arc CLI micro-app")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Audit every SVG inside a vendor `.zip` (e.g., official Microsoft Azure Icons) under `usvg`/`resvg`.
    AuditZip {
        /// Path to the `.zip` archive (e.g. Azure_Public_Service_Icons*.zip).
        zip_path: PathBuf,
        /// Optional pack ID label.
        #[arg(long, default_value = "azure-public")]
        pack_id: String,
    },
    /// Compile a vendor `.zip` archive into a local `.arcpak` file.
    ImportPack {
        zip_path: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "azure-public")]
        pack_id: String,
    },
    /// Render an `.arc.json` file headlessly to SVG, PNG, or PDF.
    Render {
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "svg")]
        format: String,
        #[arg(long, default_value_t = 2.0)]
        scale: f32,
    },
    /// Inspect a compiled `.wasm` Add-On's manifest inside the `wasmtime` sandbox.
    InspectAddon { wasm_path: PathBuf },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::AuditZip { zip_path, pack_id } => {
            let bytes = fs::read(&zip_path)?;
            let mut catalog = IconCatalog::with_starter_pack();
            let imported = catalog.import_zip_bytes(&pack_id, &pack_id, &bytes)?;
            let pack = &catalog.packs[&pack_id];
            let mut ok = 0usize;
            let mut failed = Vec::new();
            let opts = resvg::usvg::Options::default();
            for (slug, entry) in &pack.icons {
                match resvg::usvg::Tree::from_str(&entry.svg, &opts) {
                    Ok(_) => ok += 1,
                    Err(e) => failed.push(format!("{slug}: {e}")),
                }
            }
            println!(
                "Audited {imported} SVGs from {}: {ok} parsed cleanly, {} failed.",
                zip_path.display(),
                failed.len()
            );
            for err in failed.iter().take(20) {
                eprintln!("  FAIL: {err}");
            }
        }
        Command::ImportPack {
            zip_path,
            output,
            pack_id,
        } => {
            let bytes = fs::read(&zip_path)?;
            let mut catalog = IconCatalog::with_starter_pack();
            let imported = catalog.import_zip_bytes(&pack_id, &pack_id, &bytes)?;
            let pack = &catalog.packs[&pack_id];
            fs::write(&output, serde_json::to_vec_pretty(pack)?)?;
            println!("Wrote {imported} normalized icons to {}", output.display());
        }
        Command::Render {
            input,
            output,
            format,
            scale,
        } => {
            let raw = fs::read_to_string(&input)?;
            let doc = Document::from_json_str(&raw)?;
            let catalog = IconCatalog::with_starter_pack();
            match format.to_ascii_lowercase().as_str() {
                "svg" => {
                    let svg =
                        export_page_svg(&doc.pages[0], &catalog, doc.metadata.default_canvas_theme);
                    fs::write(&output, svg)?;
                }
                "png" => {
                    let png = export_page_png(
                        &doc.pages[0],
                        &catalog,
                        doc.metadata.default_canvas_theme,
                        scale,
                    )?;
                    fs::write(&output, png)?;
                }
                "pdf" => {
                    let pdf = export_document_pdf(&doc, &catalog)?;
                    fs::write(&output, pdf)?;
                }
                other => {
                    return Err(format!("unsupported format '{other}' (use svg|png|pdf)").into());
                }
            }
            println!("Rendered {} -> {}", input.display(), output.display());
        }
        Command::InspectAddon { wasm_path } => {
            let bytes = fs::read(&wasm_path)?;
            let host = NativePluginHost::new()?;
            let manifest = host.inspect_manifest(&bytes)?;
            println!("{}", serde_json::to_string_pretty(&manifest)?);
        }
    }
    Ok(())
}
