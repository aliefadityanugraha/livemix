//! Portable Project Bundle (.zip) export & import: packages the preset XML,
//! referenced media/title/LUT files, and custom categories into a single archive.
use crate::model::{InputCategory, Kind, Switcher};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BundleManifest {
    pub version: u32,
    pub preset_name: String,
    pub assets: BTreeMap<String, String>,
    pub missing_files: Vec<String>,
    #[serde(default)]
    pub categories: Vec<InputCategory>,
}

#[derive(Clone, Debug)]
pub struct BundleReport {
    pub path: String,
    pub asset_count: usize,
    pub missing_files: Vec<String>,
}

fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "asset".into()
    } else {
        out
    }
}

fn collect_input_paths(s: &Switcher) -> Vec<String> {
    let mut paths = Vec::new();
    for inp in &s.inputs {
        match &inp.kind {
            Kind::VideoFile { path }
            | Kind::AudioFile { path }
            | Kind::ImageFile { path }
            | Kind::Presentation { path }
            | Kind::GtTitle { path, .. } => {
                if !path.is_empty() && !path.starts_with("builtin:") {
                    paths.push(path.clone());
                }
            }
            Kind::VideoList { paths: list, .. } => {
                for p in list {
                    if !p.is_empty() {
                        paths.push(p.clone());
                    }
                }
            }
            _ => {}
        }
        if !inp.colour_fx.lut_path.is_empty() {
            paths.push(inp.colour_fx.lut_path.clone());
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Exports the current project + referenced local assets into a portable `.zip` bundle.
pub fn export_bundle(s: &Switcher, dest: &Path) -> Result<BundleReport, String> {
    let mut xml = crate::preset::encode(s)?;
    let file = std::fs::File::create(dest).map_err(|e| format!("Cannot create bundle: {e}"))?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut assets = BTreeMap::new();
    let mut missing = Vec::new();
    let mut used_names = std::collections::HashSet::new();

    // Process longer paths first so prefix paths cannot corrupt longer paths during replacement.
    let mut paths = collect_input_paths(s);
    paths.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    for raw in paths {
        let p = Path::new(&raw);
        if !p.is_file() {
            missing.push(raw);
            continue;
        }
        let base = sanitize_filename(p.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
        let mut entry = format!("assets/{base}");
        let mut n = 1usize;
        while !used_names.insert(entry.clone()) {
            entry = format!("assets/{n}_{base}");
            n += 1;
        }
        let mut src_file =
            std::fs::File::open(p).map_err(|e| format!("Failed reading {}: {e}", p.display()))?;
        writer
            .start_file(&entry, opts)
            .map_err(|e| format!("ZIP error: {e}"))?;
        std::io::copy(&mut src_file, &mut writer).map_err(|e| format!("ZIP write error: {e}"))?;
        let escaped_raw = xml_escape(&raw);
        xml = xml.replace(&escaped_raw, &entry);
        if escaped_raw != raw {
            xml = xml.replace(&raw, &entry);
        }
        assets.insert(entry, raw);
    }

    let manifest = BundleManifest {
        version: 1,
        preset_name: s.preset_name.clone(),
        assets: assets.clone(),
        missing_files: missing.clone(),
        categories: s.categories.clone(),
    };
    let manifest_json =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("Manifest error: {e}"))?;

    writer
        .start_file("project.livemix", opts)
        .map_err(|e| format!("ZIP error: {e}"))?;
    writer
        .write_all(xml.as_bytes())
        .map_err(|e| format!("ZIP write error: {e}"))?;

    writer
        .start_file("manifest.json", opts)
        .map_err(|e| format!("ZIP error: {e}"))?;
    writer
        .write_all(&manifest_json)
        .map_err(|e| format!("ZIP write error: {e}"))?;

    writer
        .finish()
        .map_err(|e| format!("ZIP finish error: {e}"))?;
    Ok(BundleReport {
        path: dest.display().to_string(),
        asset_count: assets.len(),
        missing_files: missing,
    })
}

/// Safely extracts a `.zip` bundle into `extract_dir` and loads its preset into `s`.
pub fn import_bundle(
    s: &mut Switcher,
    src_zip: &Path,
    extract_dir: &Path,
) -> Result<BundleReport, String> {
    let file = std::fs::File::open(src_zip).map_err(|e| format!("Cannot open bundle: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP: {e}"))?;
    std::fs::create_dir_all(extract_dir).map_err(|e| format!("Cannot create extract dir: {e}"))?;

    let mut extracted_assets = 0usize;
    let mut manifest: Option<BundleManifest> = None;
    let mut preset_xml: Option<String> = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("ZIP entry error: {e}"))?;
        let Some(rel) = entry.enclosed_name().map(PathBuf::from) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str == "manifest.json" {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Read manifest error: {e}"))?;
            manifest = serde_json::from_slice(&buf).ok();
        } else if rel_str == "project.livemix" {
            let mut buf = String::new();
            entry
                .read_to_string(&mut buf)
                .map_err(|e| format!("Read preset error: {e}"))?;
            preset_xml = Some(buf);
        } else if rel_str.starts_with("assets/") && !entry.is_dir() {
            let target = extract_dir.join(&rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Create asset dir error: {e}"))?;
            }
            let mut out =
                std::fs::File::create(&target).map_err(|e| format!("Write asset error: {e}"))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| format!("Copy asset error: {e}"))?;
            extracted_assets += 1;
        }
    }

    let mut xml = preset_xml.ok_or("Bundle is missing project.livemix")?;
    if let Some(ref m) = manifest {
        // Replace longer relative asset keys first to avoid prefix collisions.
        let mut keys: Vec<&String> = m.assets.keys().collect();
        keys.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        for rel in keys {
            let abs = xml_escape(&extract_dir.join(rel).to_string_lossy());
            xml = xml.replace(rel, &abs);
        }
        if !m.categories.is_empty() {
            s.categories = m.categories.clone();
        }
    }

    let preset_path = extract_dir.join("project.livemix");
    std::fs::write(&preset_path, &xml).map_err(|e| format!("Save extracted preset error: {e}"))?;
    let _unsupported = crate::preset::decode(s, &preset_path, &xml)?;

    Ok(BundleReport {
        path: extract_dir.display().to_string(),
        asset_count: extracted_assets,
        missing_files: manifest.map(|m| m.missing_files).unwrap_or_default(),
    })
}

/// Default folder name inside the LiveMix storage directory for imported bundles.
pub fn default_import_dir(src_zip: &Path) -> PathBuf {
    let stem = sanitize_filename(
        src_zip
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("bundle"),
    );
    crate::media::storage_folder().join("bundles").join(stem)
}
