fn main() {
    slint_build::compile_with_config(
        "panel.slint",
        slint_build::CompilerConfiguration::new()
            .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer),
    ).expect("compile link-probe panel");
}