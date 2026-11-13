use crate::json::{self, Value};
use std::sync::OnceLock;
pub fn catalog() -> &'static Value {
    static THEMES: OnceLock<Value> = OnceLock::new();
    THEMES.get_or_init(|| {
        json::parse(include_str!("../../assets/themes/catalog.json"))
            .expect("validated bundled theme catalog")
    })
}
pub fn find(id: &str) -> Option<&'static Value> {
    catalog().array().iter().find(|t| t.get("id").str() == id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_imported_palettes_are_unique_and_complete() {
        let mut ids = std::collections::HashSet::new();
        // XylarBlox Dark/Light, XylarJava's six built-ins and 45 community themes.
        assert_eq!(catalog().array().len(), 53);
        for t in catalog().array() {
            assert!(ids.insert(t.get("id").str()));
            for k in ["bg", "panel", "fg", "accent", "primary", "muted", "edge"] {
                let c = t.get(k).str();
                assert_eq!(c.len(), 7);
                assert!(u32::from_str_radix(&c[1..], 16).is_ok());
            }
            // Picture themes reference images that are bundled with the app.
            for k in ["background", "character"] {
                if let Some(file) = t.get(k).str().strip_prefix("qrc:/assets/themes/") {
                    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("assets/themes")
                        .join(file);
                    assert!(path.is_file(), "{} is missing", path.display());
                }
            }
        }
        assert!(find("java-meimei").is_some());
        assert!(
            !find("java-meimei-retro")
                .unwrap()
                .get("character")
                .str()
                .is_empty()
        );
        assert!(find("../bad").is_none());
    }
}
