fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=ui");
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/app.slint", config).expect("compile LinkEcho UI");
    if !cfg!(debug_assertions) {
        embed_resource::compile("assets/app.manifest.rc", embed_resource::NONE)
            .manifest_required()
            .expect("embed application manifest");
    }
}
