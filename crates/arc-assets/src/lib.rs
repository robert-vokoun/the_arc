//! `arc-assets` — Headless, `wasm32`-clean BYOI icon pack engine, deterministic `<defs>` SVG ID
//! namespacer, Azure taxonomy resolver, and `nucleo-matcher` fuzzy catalog search.

mod builtin_packs;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use arc_core::{BoundaryKind, IconRef};
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::ZipArchive;

/// Embedded official Azure taxonomy & search aliases (zero proprietary SVGs!).
pub const AZURE_MANIFEST_TOML: &str = include_str!("../../../catalog/azure-manifest.toml");

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("zip archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest parse error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Deserialize)]
pub struct AzureTaxonomyManifest {
    pub schema_version: u32,
    pub pack_id: String,
    pub display_name: String,
    pub official_download_url: String,
    pub services: Vec<AzureServiceTaxonomy>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AzureServiceTaxonomy {
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub resource_type: String,
    pub filename_contains: String,
    pub aliases: Vec<String>,
    pub boundary_kind: Option<BoundaryKind>,
}

impl AzureTaxonomyManifest {
    pub fn load_embedded() -> Result<Self, AssetError> {
        Ok(toml::from_str(AZURE_MANIFEST_TOML)?)
    }

    #[must_use]
    pub fn find_by_resource_type(&self, resource_type: &str) -> Option<&AzureServiceTaxonomy> {
        self.services
            .iter()
            .find(|s| s.resource_type.eq_ignore_ascii_case(resource_type))
    }

    #[must_use]
    pub fn match_filename(&self, filename: &str) -> Option<&AzureServiceTaxonomy> {
        let lower = filename.to_ascii_lowercase();
        self.services
            .iter()
            .find(|s| lower.contains(&s.filename_contains.to_ascii_lowercase()))
    }
}

/// Metadata entry for a single icon inside an `.arcpak` pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconEntry {
    pub pack_id: String,
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub aliases: Vec<String>,
    pub resource_type: Option<String>,
    /// Normalized SVG XML with deterministically namespaced `<defs>` IDs.
    pub svg: String,
}

impl IconEntry {
    #[must_use]
    pub fn icon_ref(&self) -> IconRef {
        IconRef::new(self.pack_id.clone(), self.slug.clone())
    }
}

/// Portable `.arcpak` icon pack container (used for Linux local storage, Web IndexedDB, and `/packs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconPack {
    pub pack_id: String,
    pub display_name: String,
    pub version: String,
    pub license_note: String,
    pub icons: BTreeMap<String, IconEntry>,
}

/// Optional `/packs/index.json` served by self-hosted Nginx/Caddy or `static-web-server` container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePackIndex {
    pub packs: Vec<RemotePackEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePackEntry {
    pub pack_id: String,
    pub display_name: String,
    pub url: String,
}

/// In-memory catalog indexing built-in open starter packs + all user-imported BYOI packs.
#[derive(Debug, Clone)]
pub struct IconCatalog {
    pub packs: BTreeMap<String, IconPack>,
    pub enabled_packs: BTreeSet<String>,
    pub azure_taxonomy: AzureTaxonomyManifest,
}

impl Default for IconCatalog {
    fn default() -> Self {
        Self::with_starter_pack()
    }
}

impl IconCatalog {
    #[must_use]
    pub fn with_starter_pack() -> Self {
        let azure_taxonomy =
            AzureTaxonomyManifest::load_embedded().unwrap_or(AzureTaxonomyManifest {
                schema_version: 1,
                pack_id: "azure-public".into(),
                display_name: "Microsoft Azure Architecture Icons".into(),
                official_download_url:
                    "https://learn.microsoft.com/en-us/azure/architecture/icons/".into(),
                services: Vec::new(),
            });
        let mut packs = BTreeMap::new();
        let mut enabled_packs = BTreeSet::new();
        for pack in builtin_packs::build_all_builtin_packs() {
            enabled_packs.insert(pack.pack_id.clone());
            packs.insert(pack.pack_id.clone(), pack);
        }
        Self {
            packs,
            enabled_packs,
            azure_taxonomy,
        }
    }

    pub fn register_pack(&mut self, pack: IconPack) {
        self.enabled_packs.insert(pack.pack_id.clone());
        self.packs.insert(pack.pack_id.clone(), pack);
    }

    #[must_use]
    pub fn total_enabled_icons(&self) -> usize {
        self.packs
            .iter()
            .filter(|(id, _)| self.enabled_packs.contains(*id))
            .map(|(_, p)| p.icons.len())
            .sum()
    }

    /// Group all enabled icons cleanly by category name (sorted alphabetically) for collapsible
    /// category drawers/dropdowns in the UI.
    #[must_use]
    pub fn by_category(&self) -> BTreeMap<String, Vec<&IconEntry>> {
        let mut map: BTreeMap<String, Vec<&IconEntry>> = BTreeMap::new();
        for (id, pack) in &self.packs {
            if !self.enabled_packs.contains(id) {
                continue;
            }
            for entry in pack.icons.values() {
                map.entry(entry.category.clone()).or_default().push(entry);
            }
        }
        for list in map.values_mut() {
            list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        }
        map
    }

    #[must_use]
    pub fn get(&self, icon_ref: &IconRef) -> Option<&IconEntry> {
        self.packs
            .get(&icon_ref.pack_id)
            .and_then(|p| p.icons.get(&icon_ref.slug))
    }

    /// Resolve a cloud `resource_type` (e.g. `Microsoft.Compute/virtualMachines`) to an installed
    /// Azure icon, matching `cloud-arch` / `networking` icon, or open starter fallback.
    #[must_use]
    pub fn resolve_icon_for_resource_type(&self, resource_type: &str) -> IconRef {
        if let Some(svc) = self.azure_taxonomy.find_by_resource_type(resource_type) {
            let preferred = IconRef::new(&self.azure_taxonomy.pack_id, &svc.slug);
            if self.get(&preferred).is_some() {
                return preferred;
            }
        }
        for pack in self.packs.values() {
            for entry in pack.icons.values() {
                if entry
                    .resource_type
                    .as_deref()
                    .is_some_and(|rt| rt.eq_ignore_ascii_case(resource_type))
                {
                    return entry.icon_ref();
                }
            }
        }
        IconRef::new("starter", "cloud")
    }

    /// Sub-millisecond fuzzy search across all enabled packs, names, categories, and aliases.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<&IconEntry> {
        let trimmed = query.trim();
        let all: Vec<&IconEntry> = self
            .packs
            .iter()
            .filter(|(id, _)| self.enabled_packs.contains(*id))
            .flat_map(|(_, p)| p.icons.values())
            .collect();
        if trimmed.is_empty() {
            return all.into_iter().take(limit).collect();
        }

        let mut matcher = Matcher::new(Config::DEFAULT);
        let pattern = Pattern::new(
            trimmed,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut buf = Vec::new();
        let mut scored: Vec<(u32, &IconEntry)> = Vec::new();

        for entry in all {
            let haystack = format!(
                "{} {} {} {}",
                entry.display_name,
                entry.category,
                entry.slug,
                entry.aliases.join(" ")
            );
            let utf32 = Utf32Str::new(&haystack, &mut buf);
            if let Some(score) = pattern.score(utf32, &mut matcher) {
                scored.push((score, entry));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.slug.cmp(&b.1.slug)));
        scored.into_iter().take(limit).map(|(_, e)| e).collect()
    }

    /// Unpack a user-provided `.zip` archive (e.g., official `Azure_Public_Service_Icons*.zip` or
    /// any custom SVG pack) purely in memory, deterministically namespacing every `<defs>` ID.
    pub fn import_zip_bytes(
        &mut self,
        pack_id: &str,
        display_name: &str,
        zip_bytes: &[u8],
    ) -> Result<usize, AssetError> {
        let cursor = Cursor::new(zip_bytes);
        let mut archive = ZipArchive::new(cursor)?;
        let mut icons = BTreeMap::new();

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name()?.into_owned();
            if !name.to_ascii_lowercase().ends_with(".svg") || name.contains("__MACOSX") {
                continue;
            }
            let mut raw_svg = String::new();
            if file.read_to_string(&mut raw_svg).is_err() {
                continue;
            }

            let file_stem = name
                .rsplit('/')
                .next()
                .unwrap_or(&name)
                .trim_end_matches(".svg")
                .trim_end_matches(".SVG");

            let (slug, friendly_name, category, aliases, resource_type) =
                if let Some(tax) = self.azure_taxonomy.match_filename(file_stem) {
                    (
                        tax.slug.clone(),
                        tax.display_name.clone(),
                        tax.category.clone(),
                        tax.aliases.clone(),
                        Some(tax.resource_type.clone()),
                    )
                } else {
                    let inferred_cat = name.split('/').rev().nth(1).unwrap_or("Custom").to_string();
                    let clean_slug = slugify_azure_filename(file_stem);
                    let clean_name = clean_slug.replace('-', " ");
                    (clean_slug, clean_name, inferred_cat, Vec::new(), None)
                };

            let prefix = format!("arc_{}_{}", sanitize_ident(pack_id), sanitize_ident(&slug));
            let namespaced_svg = namespace_svg_ids(&raw_svg, &prefix);

            icons.insert(
                slug.clone(),
                IconEntry {
                    pack_id: pack_id.to_string(),
                    slug,
                    display_name: friendly_name,
                    category,
                    aliases,
                    resource_type,
                    svg: namespaced_svg,
                },
            );
        }

        let count = icons.len();
        self.register_pack(IconPack {
            pack_id: pack_id.to_string(),
            display_name: display_name.to_string(),
            version: "imported".to_string(),
            license_note: "User-imported icon pack; subject to original vendor license terms."
                .to_string(),
            icons,
        });
        Ok(count)
    }
}

/// Deterministically prefix every `id="..."`, `url(#...)`, `href="#..."`, and `xlink:href="#..."`
/// inside an SVG so multiple official Azure icons never collide on generic gradient IDs (`id="a"`).
/// Visual output remains 100% pixel-identical.
#[must_use]
pub fn namespace_svg_ids(svg: &str, prefix: &str) -> String {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = svg;
    while let Some(pos) = rest.find("id=\"") {
        let after = &rest[pos + 4..];
        if let Some(end) = after.find('"') {
            let id = &after[..end];
            if !id.is_empty() && !id.starts_with(prefix) && !ids.iter().any(|x| x == id) {
                ids.push(id.to_string());
            }
            rest = &after[end + 1..];
        } else {
            break;
        }
    }

    if ids.is_empty() {
        return svg.to_string();
    }

    // Sort longest IDs first to avoid partial prefix replacement edge cases.
    ids.sort_by_key(|id| std::cmp::Reverse(id.len()));
    let mut out = svg.to_string();
    for id in ids {
        let namespaced = format!("{prefix}_{id}");
        out = out.replace(&format!("id=\"{id}\""), &format!("id=\"{namespaced}\""));
        out = out.replace(&format!("url(#{id})"), &format!("url(#{namespaced})"));
        out = out.replace(
            &format!("href=\"#{id}\""),
            &format!("href=\"#{namespaced}\""),
        );
        out = out.replace(
            &format!("xlink:href=\"#{id}\""),
            &format!("xlink:href=\"#{namespaced}\""),
        );
    }
    out
}

fn slugify_azure_filename(stem: &str) -> String {
    let stripped = stem
        .split_once("-icon-service-")
        .map_or(stem, |(_, right)| right);
    let mut out = String::with_capacity(stripped.len());
    let mut last_dash = false;
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

fn sanitize_ident(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    #[test]
    fn builtin_open_libraries_provide_comprehensive_catalog() {
        let catalog = IconCatalog::with_starter_pack();
        assert!(
            catalog.total_enabled_icons() >= 50,
            "expected >= 50 built-in open icons, got {}",
            catalog.total_enabled_icons()
        );
        let cats = catalog.by_category();
        assert!(cats.contains_key("Compute"));
        assert!(cats.contains_key("Networking"));
        assert!(cats.contains_key("Databases & Analytics"));
        assert!(cats.contains_key("Flowchart & Shapes"));
    }

    #[test]
    fn namespaces_azure_gradient_defs_without_collisions() {
        let sample = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="a"><stop offset="0"/></linearGradient></defs><rect fill="url(#a)"/><use href="#a"/></svg>"##;
        let out = namespace_svg_ids(sample, "arc_az_00046");
        assert!(out.contains("id=\"arc_az_00046_a\""));
        assert!(out.contains("url(#arc_az_00046_a)"));
        assert!(out.contains("href=\"#arc_az_00046_a\""));
        assert!(!out.contains("id=\"a\""));
    }

    #[test]
    fn imports_synthetic_azure_zip_and_fuzzy_searches_aliases() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zw.start_file(
                "Azure_Public_Service_Icons/Icons/containers/10023-icon-service-Kubernetes-Services.svg",
                opts,
            )
            .unwrap();
            zw.write_all(
                br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><defs><linearGradient id="a"/></defs><rect width="18" height="18" fill="url(#a)"/></svg>"##,
            )
            .unwrap();
            zw.finish().unwrap();
        }

        let mut catalog = IconCatalog::with_starter_pack();
        let imported = catalog
            .import_zip_bytes("azure-public", "Azure Public", buf.get_ref())
            .expect("zip import");
        assert_eq!(imported, 1);

        let results = catalog.search("aks", 5);
        assert!(results.iter().any(|e| e.slug == "kubernetes-services"));
        let entry = catalog
            .get(&IconRef::new("azure-public", "kubernetes-services"))
            .unwrap();
        assert!(!entry.svg.contains("id=\"a\""));
    }
}
