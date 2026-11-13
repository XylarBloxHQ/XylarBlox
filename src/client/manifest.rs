//! Roblox's Windows package manifest (`rbxPkgManifest.txt`, format `v0`).
use crate::Result;

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    pub md5: String,
    pub compressed: u64,
    pub size: u64,
    /// Destination below the version folder, `/`-separated.
    pub folder: &'static str,
}
/// Where each official Windows player package is extracted.
const FOLDERS: &[(&str, &str)] = &[
    ("RobloxApp.zip", ""),
    ("redist.zip", ""),
    ("WebView2.zip", ""),
    ("shaders.zip", "shaders"),
    ("ssl.zip", "ssl"),
    ("WebView2RuntimeInstaller.zip", "WebView2RuntimeInstaller"),
    ("content-avatar.zip", "content/avatar"),
    ("content-configs.zip", "content/configs"),
    ("content-fonts.zip", "content/fonts"),
    ("content-sky.zip", "content/sky"),
    ("content-sounds.zip", "content/sounds"),
    ("content-textures2.zip", "content/textures"),
    ("content-models.zip", "content/models"),
    ("content-platform-fonts.zip", "PlatformContent/pc/fonts"),
    (
        "content-platform-dictionaries.zip",
        "PlatformContent/pc/shared_compression_dictionaries",
    ),
    ("content-terrain.zip", "PlatformContent/pc/terrain"),
    ("content-textures3.zip", "PlatformContent/pc/textures"),
    ("extracontent-luapackages.zip", "ExtraContent/LuaPackages"),
    ("extracontent-translations.zip", "ExtraContent/translations"),
    ("extracontent-models.zip", "ExtraContent/models"),
    ("extracontent-textures.zip", "ExtraContent/textures"),
    ("extracontent-places.zip", "ExtraContent/places"),
];
pub const LIMIT: u64 = 1024 * 1024 * 1024;

pub fn parse(text: &str) -> Result<Vec<Package>> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if lines.first() != Some(&"v0") {
        return Err("Roblox changed its package manifest format; this XylarBlox version cannot install it safely".into());
    }
    let rest: Vec<&str> = lines[1..]
        .iter()
        .copied()
        .filter(|l| !l.is_empty())
        .collect();
    if !rest.len().is_multiple_of(4) || rest.len() > 4 * 100 {
        return Err("Roblox package manifest is malformed".into());
    }
    let mut out = vec![];
    for chunk in rest.chunks(4) {
        let name = chunk[0];
        let md5 = chunk[1].to_ascii_lowercase();
        let compressed: u64 = chunk[2].parse().map_err(|_| "Invalid package size")?;
        let size: u64 = chunk[3].parse().map_err(|_| "Invalid package size")?;
        if md5.len() != 32 || !md5.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("Package {name} has no valid checksum"));
        }
        if compressed == 0 || compressed > LIMIT || size > 4 * LIMIT {
            return Err(format!("Package {name} is outside the size limit"));
        }
        if !name.ends_with(".zip") {
            // Installer executables are listed too; the player never needs them.
            continue;
        }
        let folder = FOLDERS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, f)| *f)
            .ok_or_else(|| {
                format!("Roblox added an unknown package ({name}). Update XylarBlox to install this Roblox version.")
            })?;
        out.push(Package {
            name: name.into(),
            md5,
            compressed,
            size,
            folder,
        });
    }
    if !out.iter().any(|p| p.name == "RobloxApp.zip") {
        return Err("Roblox package manifest does not contain the player".into());
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = "v0\r\nRobloxApp.zip\r\n1a428f4eac1a097aafcca018aab67d93\r\n139418921\r\n175896107\r\ncontent-terrain.zip\r\nfe7b3ecee91e83f9fade72e8b0f4d47f\r\n4807\r\n47610\r\nRobloxPlayerInstaller.exe\r\n5db9a06e85a9e7de4e5fe32278c32e04\r\n13764560\r\n13764560\r\n";
    #[test]
    fn parses_real_manifest_layout_and_skips_installers() {
        let p = parse(SAMPLE).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[1].folder, "PlatformContent/pc/terrain");
        assert_eq!(p[0].compressed, 139_418_921);
    }
    #[test]
    fn rejects_unknown_packages_bad_checksums_and_formats() {
        assert!(parse(&SAMPLE.replace("content-terrain", "content-new")).is_err());
        assert!(parse(&SAMPLE.replace("fe7b3ecee91e83f9fade72e8b0f4d47f", "zz")).is_err());
        assert!(parse(&SAMPLE.replace("v0", "v1")).is_err());
        assert!(parse("v0\nRobloxApp.zip\n").is_err());
        assert!(parse(&SAMPLE.replace("RobloxApp", "Other")).is_err());
    }
}
