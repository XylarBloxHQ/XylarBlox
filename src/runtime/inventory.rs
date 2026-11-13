use super::{macoblox as mac, managed::read_receipt, releases};
use crate::json::{Value, obj};
use std::path::Path;

/// Installation state of XylarBlox's private engine and Roblox client.
pub fn scan(data: &Path) -> Value {
    let r = read_receipt(data).ok();
    let location = mac::location(data);
    let installed = location.is_some();
    let legacy = r
        .as_ref()
        .is_some_and(|r| r.get("directory").str().is_empty());
    let version = if installed {
        r.as_ref().map(|r| r.get("version").str()).unwrap_or("")
    } else {
        ""
    };
    obj([
        ("id", releases::ID.into()),
        ("name", "MacOBlox".into()),
        ("repository", releases::REPOSITORY.into()),
        ("installed", installed.into()),
        ("owned", (installed && r.is_some()).into()),
        ("version", version.into()),
        ("directory", location.unwrap_or_default().into()),
        ("clientInstalled", mac::client_installed(data).into()),
        ("clientVersion", mac::client_version(data).into()),
        ("clientBuild", mac::client_build(data).into()),
        (
            "clientDirectory",
            mac::client_bundle(data)
                .to_string_lossy()
                .into_owned()
                .into(),
        ),
        (
            "importAvailable",
            super::macoblox_client::legacy_bundle().is_dir().into(),
        ),
        ("migrationRequired", legacy.into()),
        (
            "legacyOwned",
            mac::base(data).join("legacy-install.json").is_file().into(),
        ),
        ("cordialLeftover", super::legacy::cordial_bytes(data).into()),
        (
            "status",
            if installed {
                "Installed privately"
            } else if legacy {
                "Private migration required"
            } else {
                "Not installed"
            }
            .into(),
        ),
    ])
}
