#[path = "src/shape_fixture_guard.rs"]
mod shape_fixture_guard;

fn compile_shape_fixture(name: &str) {
    // The three pinned, opt-in fixtures draw only rectangles. With
    // EmbedForSoftwareRenderer Slint also emitted host-selected bitmap fonts
    // despite not using text. EmbedFiles avoids that unused font resource.
    // Explicitly fail if a future fixture introduces text, images, other
    // item types or an embedded resource; that needs a separate asset audit.
    slint_build::compile_with_config(
        format!("{name}.slint"),
        slint_build::CompilerConfiguration::new()
            .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles),
    ).expect("compile opt-in Slint shape fixture");
    let generated = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"))
        .join(format!("{name}.rs"));
    let source = std::fs::read_to_string(generated).expect("read generated Slint shape fixture");
    shape_fixture_guard::validate_generated(&source)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
}

fn main() {
    if std::env::var_os("CARGO_FEATURE_SLINT_ABOUT").is_some() {
        compile_shape_fixture("about");
        return;
    }
    // Compile the shared contract first. The final compile points the
    // include_modules! macro at the experimental panel, not the swatches.
    compile_shape_fixture("theme-contract");
    compile_shape_fixture("panel");
}
