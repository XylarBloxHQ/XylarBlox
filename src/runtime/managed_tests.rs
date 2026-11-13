use super::{
    managed::*,
    releases::{Artifact, Release},
};
use crate::net::digest::Sha256;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("xylar-managed-{}", crate::core::unique()));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn release(bytes: &[u8], version: &str) -> Release {
    let mut sha = Sha256::default();
    sha.update(bytes);
    Release {
        version: version.into(),
        page: format!("https://github.com/narezy/MacOBlox/releases/tag/{version}"),
        artifact: Artifact {
            name: "MacOBlox-0.13-x86_64.flatpak".into(),
            url: format!(
                "https://github.com/narezy/MacOBlox/releases/download/{version}/MacOBlox-0.13-x86_64.flatpak"
            ),
            bytes: bytes.len() as u64,
            sha256: sha.finish(),
        },
    }
}
fn no_staging_left(dir: &Temp) -> bool {
    root(&dir.0).read_dir().map_or(true, |mut entries| {
        entries.all(|e| {
            !e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("staging-")
        })
    })
}
#[test]
fn truncated_or_tampered_bundle_is_never_activated() {
    let dir = Temp::new();
    let r = release(b"verified flatpak bundle bytes", "v0.13");
    for payload in [b"truncated".as_slice(), b"tampered flatpak bundle bytes"] {
        let payload = payload.to_vec();
        assert!(
            install_with(
                &dir.0,
                &r,
                &AtomicBool::new(false),
                |_| {},
                &move |_, p, _, _| fs::write(p, &payload).map_err(|e| e.to_string()),
            )
            .is_err()
        );
        assert!(read_receipt(&dir.0).is_err());
        assert!(no_staging_left(&dir));
    }
}
#[test]
fn cancelled_transfer_does_not_activate_or_leave_staging() {
    let dir = Temp::new();
    let r = release(b"bundle", "v0.13");
    let flag = AtomicBool::new(false);
    assert!(
        install_with(&dir.0, &r, &flag, |_| {}, &|_, p, cancel, _| {
            fs::write(p, b"partial").map_err(|e| e.to_string())?;
            cancel.store(true, Ordering::Relaxed);
            Err("Test transfer cancelled".into())
        })
        .is_err()
    );
    assert!(read_receipt(&dir.0).is_err());
    assert!(no_staging_left(&dir));
}
#[test]
fn removal_requires_an_owned_private_receipt() {
    let dir = Temp::new();
    assert!(remove(&dir.0, &AtomicBool::new(false), |_| {}).is_err());
    fs::create_dir_all(root(&dir.0)).unwrap();
    // A pre-0.3 receipt describes an external app; never uninstall it here.
    fs::write(
        root(&dir.0).join("installed.json"),
        format!(
            r#"{{"backend":"macoblox","version":"v0.13","directory":"","sha256":"{}"}}"#,
            "a".repeat(64)
        ),
    )
    .unwrap();
    assert!(remove(&dir.0, &AtomicBool::new(false), |_| {}).is_err());
    assert!(root(&dir.0).join("installed.json").exists());
}
#[test]
fn confirmation_is_required_before_runtime_operations() {
    let dir = Temp::new();
    let data = dir.0.join("data");
    let mut app = crate::core::App::new(data.clone()).unwrap();
    app.dispatch("runtimeDependencies", crate::json::obj([]));
    assert!(app.error);
    app.dispatch("runtimeInstall", crate::json::obj([]));
    assert!(app.error);
    assert!(!root(&data).exists());
}
