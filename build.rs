use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn collect(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) {
    if !dir.exists() {
        return;
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read asset directory")
        .filter_map(|entry| entry.ok())
        .collect();
    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, base, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .expect("asset under base")
                .to_string_lossy()
                .replace('\\', "/");
            let abs = fs::canonicalize(&path).unwrap_or(path);
            out.push((rel, abs.to_string_lossy().into_owned()));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let mut files = Vec::new();
    for sub in ["skills", "specs"] {
        let dir = manifest.join(sub);
        println!("cargo:rerun-if-changed={}", dir.display());
        collect(&dir, &manifest, &mut files);
    }

    let mut out = String::new();
    out.push_str("pub struct BundledFile { pub path: &'static str, pub content: &'static str }\n");
    out.push_str("pub static BUNDLED_FILES: &[BundledFile] = &[\n");
    for (rel, abs) in &files {
        let literal = format!("{:?}", abs);
        out.push_str(&format!(
            "    BundledFile {{ path: {:?}, content: include_str!({}) }},\n",
            rel, literal
        ));
    }
    out.push_str("];\n");

    let out_path = PathBuf::from(env::var("OUT_DIR").expect("out dir")).join("bundled.rs");
    fs::write(out_path, out).expect("write bundled.rs");
}
