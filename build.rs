fn main() {
    println!("cargo::rerun-if-changed=web/egui-imports.txt");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32")
        && std::env::var_os("CARGO_FEATURE_DESKTOP").is_some()
    {
        // Older quad-url/sapp-jsutils/quad-snd externs lack wasm_import_module.
        // Allow only used imports supplied by the versioned browser bundles.
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!(
            "cargo::rustc-link-arg-bin=nelinka=--allow-undefined-file={root}/web/egui-imports.txt"
        );
    }
}
