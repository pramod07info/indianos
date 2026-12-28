// Compile-time policy for the pinned Slint 1.19.1 shape-only lab.
// Not a sandbox: future text/images require an explicit asset/provenance design.
pub fn validate_generated(source: &str) -> Result<(), &'static str> {
    let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
    for resource in [
        "SLINT_EMBEDDED_RESOURCE_",
        "BitmapFont",
        "register_bitmap_font",
        "register_font",
        "include_bytes!",
        "load_from_embedded_data",
        "load_from_path",
    ] {
        if compact.contains(resource) {
            return Err("shape-only Slint fixture contains a font or embedded asset");
        }
    }

    // The pinned Rust generator uses raw identifiers for its native item
    // types. Admit only the fixture's shapes and input controls; new item
    // kinds must be reviewed before using the fontless resource mode.
    let mut window = false;
    let mut rectangle = false;
    for (index, _) in compact.match_indices("sp::r#") {
        let name: String = compact[index + "sp::r#".len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        match name.as_str() {
            "WindowItem" => window = true,
            "Rectangle" | "BasicBorderRectangle" => rectangle = true,
            "TouchArea" | "FocusScope" | "EventResult" => (),
            _ => return Err("unreviewed item type in shape-only Slint fixture"),
        }
    }
    if !window || !rectangle {
        return Err("expected pinned Slint shape generator output");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: &str = "root: sp :: r#WindowItem, rect: sp :: r#Rectangle, \
                         keyboard: sp :: r#FocusScope, touch: sp :: r#TouchArea, \
                         response: sp :: r#EventResult";

    #[test]
    fn accepts_only_current_shapes_and_input_controls() {
        assert_eq!(validate_generated(SHAPES), Ok(()));
        assert_eq!(validate_generated("root: sp::r#WindowItem, rect: sp::r#Rectangle"), Ok(()));
        assert_eq!(validate_generated("root: sp::r#WindowItem, rect: sp::r#BasicBorderRectangle"), Ok(()));
    }

    #[test]
    fn refuses_text_images_and_unreviewed_items() {
        for item in ["Text", "TextInput", "ImageItem", "Path", "UnknownItem"] {
            assert!(validate_generated(&format!("{SHAPES} sp::r#{item}")).is_err());
        }
    }

    #[test]
    fn refuses_generated_font_and_asset_payloads() {
        for marker in ["BitmapFont", "register_bitmap_font", "SLINT_EMBEDDED_RESOURCE_0",
                       "include_bytes !", "register_font", "load_from_embedded_data",
                       "load_from_path"] {
            assert!(validate_generated(&format!("{SHAPES} {marker}")).is_err());
        }
    }

    #[test]
    fn refuses_missing_expected_generator_output() {
        assert!(validate_generated("").is_err());
        assert!(validate_generated("sp::r#WindowItem").is_err());
        assert!(validate_generated("sp::r#Rectangle").is_err());
    }
}
