fn main() {
    // Compile the shared contract first. The final compile points the
    // include_modules! macro at the experimental panel, not the swatches.
    slint_build::compile_with_config(
        "theme-contract.slint",
        slint_build::CompilerConfiguration::new()
            .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer),
    ).expect("compile shared IndianOS theme contract");

    slint_build::compile_with_config(
        "panel.slint",
        slint_build::CompilerConfiguration::new()
            .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer),
    ).expect("compile link-probe panel");
}