//! Writes the TypeScript contract of every module into its frontend layer.

use std::path::PathBuf;

fn main() {
    let layers = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../layers");
    for (file, export) in angonan_app::plugins::bindings() {
        let path = layers.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        export(&path);
        println!("{file}");
    }
}
