use std::fs;
use std::path::Path;

fn main() {
    let root = Path::new("../../templates");
    println!("cargo:rerun-if-changed={}", root.display());
    emit_dir(root);
}

fn emit_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        println!("cargo:rerun-if-changed={}", path.display());
        if path.is_dir() {
            emit_dir(&path);
        }
    }
}
