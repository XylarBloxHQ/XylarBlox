//! Online integration tests against Roblox's live deployment service. They are
//! ignored by default: run `cargo test --test online -- --ignored`.
//!
//! The operating system's publisher-signature check (Authenticode / codesign)
//! can only run on Windows / macOS. Here it is replaced by a structural check,
//! so a pass proves download, checksum, CRC and extraction, not activation on
//! the target operating system and not that a game starts.
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};
use xylarblox::client::{self, Sources, Target};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn scratch() -> Scratch {
    let p = std::env::temp_dir().join(format!("xylar-online-{}", xylarblox::core::unique()));
    fs::create_dir_all(&p).unwrap();
    Scratch(p)
}
fn run(
    target: Target,
    check: &dyn Fn(Target, &std::path::Path) -> xylarblox::Result<()>,
) -> Scratch {
    let t = scratch();
    let latest = client::latest(target).unwrap();
    let mut last = 0;
    let installed = client::install_with(
        &t.0,
        target,
        &latest,
        &AtomicBool::new(false),
        |v| {
            if let Some(n) = v.get("received").u64() {
                assert!(n >= last || v.get("stage").str() != "Downloading");
                last = n;
            }
        },
        &Sources {
            manifest: &|upload| {
                xylarblox::net::text_request(
                    &format!("https://setup.rbxcdn.com/{upload}-rbxPkgManifest.txt"),
                    64 * 1024,
                )
            },
            fetch: &|url, path, expected, limit, cancel, progress| {
                xylarblox::net::download::file(url, path, expected, limit, cancel, progress)
            },
            verify: check,
        },
    )
    .unwrap();
    assert!(installed);
    let i = client::installed(&t.0, target).unwrap();
    assert_eq!(i.upload, latest.upload);
    t
}

#[test]
#[ignore = "downloads the live Windows player (~250 MB)"]
fn live_windows_player_downloads_verifies_and_extracts() {
    let t = run(Target::Windows, &|target, dir| {
        let exe = fs::read(client::executable(dir, target)).map_err(|e| e.to_string())?;
        assert_eq!(&exe[..2], b"MZ");
        Ok(())
    });
    let i = client::installed(&t.0, Target::Windows).unwrap();
    for required in [
        "AppSettings.xml",
        "content/fonts",
        "PlatformContent/pc/textures",
        "ExtraContent/LuaPackages",
        "shaders",
        "ssl/cacert.pem",
    ] {
        assert!(i.dir.join(required).exists(), "{required}");
    }
}

#[test]
#[ignore = "downloads the live macOS player (~160 MB)"]
fn live_mac_player_downloads_and_carries_roblox_signature() {
    let t = run(Target::Mac, &|target, dir| {
        let exe = fs::read(client::executable(dir, target)).map_err(|e| e.to_string())?;
        assert!([b"\xcf\xfa\xed\xfe".as_slice(), b"\xca\xfe\xba\xbe"].contains(&&exe[..4]));
        // The embedded CMS signature names the publisher codesign reports.
        let needle = b"Developer ID Application: Roblox Corporation";
        assert!(exe.windows(needle.len()).any(|w| w == needle));
        Ok(())
    });
    let i = client::installed(&t.0, Target::Mac).unwrap();
    assert!(i.dir.join("RobloxPlayer.app/Contents/Info.plist").is_file());
}
