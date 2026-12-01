fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer);
    if let Err(err) = slint_build::compile_with_config("ui/spike.slint", config) {
        panic!("slint-build failed: {err}");
    }
}
