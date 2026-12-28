//! Pone el icono en el ejecutable de Windows. GPUI ya incluye el manifiesto.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=packaging/windows/terminal-gpui.rc");
        println!("cargo:rerun-if-changed=assets/terminal-gpui.ico");
        embed_resource::compile("packaging/windows/terminal-gpui.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
