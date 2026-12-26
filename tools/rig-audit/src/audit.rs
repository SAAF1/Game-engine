//! Deterministic directory walker, `.model.ron`/`.glb` pairing, and report formatting.

use crate::checks::{AuditPolicy, Category, FileStats, Finding, Severity, audit_glb_bytes};
use crate::manifest::ModelManifest;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// Complete structured report across all audited GLB / `.model.ron` assets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditReport {
    pub root: String,
    pub files: Vec<FileStats>,
    pub findings: Vec<Finding>,
    pub counts_by_category: BTreeMap<String, usize>,
    pub error_count: usize,
    pub warning_count: usize,
}

impl AuditReport {
    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }
}

/// Audits all `.model.ron` and `.glb` files discovered under `roots` (deterministic sorted order).
pub fn audit_paths(root_label: &Path, roots: &[PathBuf], policy: AuditPolicy) -> io::Result<AuditReport> {
    let mut manifests = Vec::new();
    let mut glbs = Vec::new();

    for r in roots {
        if r.is_file() {
            classify_file(r, &mut manifests, &mut glbs);
        } else if r.is_dir() {
            collect_files(r, &mut manifests, &mut glbs)?;
        }
    }
    manifests.sort();
    glbs.sort();

    let mut manifest_by_glb: BTreeMap<PathBuf, ModelManifest> = BTreeMap::new();
    let mut findings = Vec::new();
    let mut files = Vec::new();

    for mpath in &manifests {
        let rel = rel_display(root_label, mpath);
        match ModelManifest::load(mpath) {
            Ok(manifest) => {
                let dir = mpath.parent().unwrap_or(Path::new(""));
                for gltf_rel in std::iter::once(&manifest.gltf_path).chain(&manifest.gltf_path_astc) {
                    let target = dir.join(gltf_rel);
                    if !target.exists() {
                        findings.push(Finding {
                            file: rel.clone(),
                            category: Category::LodManifest,
                            severity: Severity::Error,
                            code: "manifest-missing-glb".into(),
                            subject: gltf_rel.display().to_string(),
                            message: format!("manifest references missing GLB `{}`", target.display()),
                        });
                    } else {
                        manifest_by_glb.insert(target, manifest.clone());
                    }
                }
            }
            Err(err) => {
                findings.push(Finding {
                    file: rel,
                    category: Category::LodManifest,
                    severity: Severity::Error,
                    code: "manifest-parse-error".into(),
                    subject: "model.ron".into(),
                    message: err,
                });
            }
        }
    }

    let mut audited_glbs: BTreeSet<PathBuf> = BTreeSet::new();
    for glb_path in glbs {
        if !audited_glbs.insert(glb_path.clone()) {
            continue;
        }
        let rel = rel_display(root_label, &glb_path);
        let bytes = std::fs::read(&glb_path)?;
        let manifest = manifest_by_glb.get(&glb_path);
        let (stats, file_findings) = audit_glb_bytes(&rel, &bytes, manifest, policy);
        files.push(stats);
        findings.extend(file_findings);
    }

    findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.subject.cmp(&b.subject))
    });

    let mut counts_by_category = BTreeMap::new();
    let mut error_count = 0usize;
    let mut warning_count = 0usize;
    for f in &findings {
        *counts_by_category.entry(f.category.as_str().to_string()).or_insert(0) += 1;
        match f.severity {
            Severity::Error => error_count += 1,
            Severity::Warning => warning_count += 1,
        }
    }

    Ok(AuditReport {
        root: root_label.display().to_string(),
        files,
        findings,
        counts_by_category,
        error_count,
        warning_count,
    })
}

fn classify_file(path: &Path, manifests: &mut Vec<PathBuf>, glbs: &mut Vec<PathBuf>) {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.ends_with(".model.ron") {
        manifests.push(path.to_path_buf());
    } else if name.ends_with(".glb") {
        glbs.push(path.to_path_buf());
    }
}

fn collect_files(dir: &Path, manifests: &mut Vec<PathBuf>, glbs: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .collect::<io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) == Some("target") {
                continue;
            }
            collect_files(&path, manifests, glbs)?;
        } else {
            classify_file(&path, manifests, glbs);
        }
    }
    Ok(())
}

fn rel_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Formats a concise human-readable summary table and finding list.
pub fn format_text_report(report: &AuditReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "=== GLB Rig, Skin, Morph-Target & LOD Audit ===\nRoot: {}\nGLB files audited: {}\nFindings: {} total ({} errors, {} warnings)\n\n",
        report.root,
        report.files.len(),
        report.findings.len(),
        report.error_count,
        report.warning_count,
    ));

    out.push_str("--- Audited GLB Inventory ---\n");
    out.push_str(&format!(
        "{:<48} {:>9} {:>5} {:>6} {:>8} {:>5} {:>6} {:>5} {:>5}\n",
        "File", "Bytes", "Nodes", "Meshes", "Tris", "Skins", "Morphs", "Anims", "Imgs"
    ));
    for f in &report.files {
        out.push_str(&format!(
            "{:<48} {:>9} {:>5} {:>6} {:>8} {:>5} {:>6} {:>5} {:>5}\n",
            f.file, f.bytes, f.nodes, f.meshes, f.triangles, f.skins, f.morph_targets, f.animations, f.images
        ));
    }

    out.push_str("\n--- Findings by Category ---\n");
    for cat in [
        Category::GlbStructure,
        Category::Geometry,
        Category::SkinRig,
        Category::MorphTargets,
        Category::Animation,
        Category::LodManifest,
    ] {
        let count = report.counts_by_category.get(cat.as_str()).copied().unwrap_or(0);
        out.push_str(&format!("  {:<18} {count}\n", cat.as_str()));
    }

    if !report.findings.is_empty() {
        out.push_str("\n--- Detailed Findings ---\n");
        for f in &report.findings {
            let sev = match f.severity {
                Severity::Error => "ERR ",
                Severity::Warning => "WARN",
            };
            out.push_str(&format!(
                "[{sev}] {}  ({:<13} / {})  [{}]  {}\n",
                f.file,
                f.category.as_str(),
                f.code,
                f.subject,
                f.message
            ));
        }
    }
    out
}
