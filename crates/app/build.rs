//! Embeds the application icon (`assets/icons/sikandar.ico`) into the Windows executable.

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo::rerun-if-changed=sikandar.rc");
    println!("cargo::rerun-if-changed=../../assets/icons/sikandar.ico");
    embed_resource::compile("sikandar.rc", embed_resource::NONE).manifest_optional()
}
