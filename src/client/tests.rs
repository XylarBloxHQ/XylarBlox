//! Offline contract tests. Fixture archives are test doubles, not Roblox; the
//! signature verifier is replaced because Authenticode/codesign exist only on
//! their own operating systems.
use super::*;
use std::cell::RefCell;

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn temp() -> Temp {
    let p = std::env::temp_dir().join(format!("xylar-client-{}", crate::core::unique()));
    fs::create_dir_all(&p).unwrap();
    Temp(p)
}
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}
fn version(n: u8) -> Version {
    Version {
        version: format!("0.746.0.{n}"),
        upload: format!("version-{}", format!("{n:x}").repeat(16)),
    }
}
fn package_line(name: &str, file: &str) -> String {
    let len = fs::metadata(fixture(file)).unwrap().len();
    format!(
        "{name}\n{}\n{len}\n{len}\n",
        crate::net::md5::file(&fixture(file)).unwrap()
    )
}
fn manifest() -> String {
    format!(
        "v0\n{}{}RobloxPlayerInstaller.exe\n{}\n10\n10\n",
        package_line("RobloxApp.zip", "win-RobloxApp.zip"),
        package_line("content-terrain.zip", "package.zip"),
        "0".repeat(32)
    )
}
fn copy_fixture(
    url: &str,
    path: &Path,
    expected: Option<u64>,
    _limit: u64,
    _cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    assert!(
        url.starts_with("https://setup.rbxcdn.com/version-")
            || url.starts_with("https://setup.rbxcdn.com/mac/version-")
    );
    let name = if url.ends_with("RobloxApp.zip") {
        "win-RobloxApp.zip"
    } else if url.ends_with("content-terrain.zip") {
        "package.zip"
    } else if url.ends_with("-RobloxPlayer.zip") {
        "mac-RobloxPlayer.zip"
    } else {
        panic!("unexpected package {url}")
    };
    fs::copy(fixture(name), path).map_err(|e| e.to_string())?;
    let n = fs::metadata(path).unwrap().len();
    progress(n, expected.unwrap_or(0));
    Ok(())
}
fn ok_verify(_: Target, _: &Path) -> Result<()> {
    Ok(())
}
fn install_win(
    data: &Path,
    v: &Version,
    verify: &dyn Fn(Target, &Path) -> Result<()>,
) -> Result<bool> {
    let m = manifest();
    install_with(
        data,
        Target::Windows,
        v,
        &AtomicBool::new(false),
        |_| {},
        &Sources {
            manifest: &|_| Ok(m.clone()),
            fetch: &copy_fixture,
            verify,
        },
    )
}
fn staging_clean(data: &Path) -> bool {
    fs::read_dir(root(data)).map_or(true, |mut d| {
        d.all(|e| {
            !e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("staging-")
        })
    })
}

#[test]
fn windows_packages_install_into_their_folders_with_real_progress() {
    let t = temp();
    let events = RefCell::new(vec![]);
    let m = manifest();
    assert!(
        install_with(
            &t.0,
            Target::Windows,
            &version(1),
            &AtomicBool::new(false),
            |v| events.borrow_mut().push(v),
            &Sources {
                manifest: &|upload| {
                    assert_eq!(upload, version(1).upload);
                    Ok(m.clone())
                },
                fetch: &copy_fixture,
                verify: &ok_verify,
            },
        )
        .unwrap()
    );
    let i = installed(&t.0, Target::Windows).unwrap();
    assert_eq!(i.version, "0.746.0.1");
    assert!(i.dir.join("RobloxCrashHandler.exe").is_file());
    assert!(i.dir.join("AppSettings.xml").is_file());
    assert!(
        i.dir
            .join("PlatformContent/pc/terrain/content/fonts/notes.txt")
            .is_file()
    );
    assert!(!i.dir.join("RobloxPlayerInstaller.exe").exists());
    let downloads: Vec<u64> = events
        .borrow()
        .iter()
        .filter(|v| v.get("stage").str() == "Downloading")
        .map(|v| v.get("received").u64().unwrap())
        .collect();
    assert!(downloads.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(
        downloads.last().copied(),
        events.borrow().iter().find_map(|v| v.get("total").u64())
    );
    assert!(staging_clean(&t.0));
    // Already current: no work, still installed.
    assert!(!install_win(&t.0, &version(1), &ok_verify).unwrap());
}

#[test]
fn checksum_signature_and_cancellation_failures_keep_the_old_version() {
    let t = temp();
    install_win(&t.0, &version(1), &ok_verify).unwrap();
    let bad = manifest().replacen(
        &crate::net::md5::file(&fixture("win-RobloxApp.zip")).unwrap(),
        &"0".repeat(32),
        1,
    );
    let err = install_with(
        &t.0,
        Target::Windows,
        &version(2),
        &AtomicBool::new(false),
        |_| {},
        &Sources {
            manifest: &|_| Ok(bad.clone()),
            fetch: &copy_fixture,
            verify: &ok_verify,
        },
    )
    .unwrap_err();
    assert!(err.contains("checksum"), "{err}");
    let rejected = install_win(&t.0, &version(2), &|_, _| Err("unsigned".into())).unwrap_err();
    assert_eq!(rejected, "unsigned");
    let m = manifest();
    assert!(
        install_with(
            &t.0,
            Target::Windows,
            &version(2),
            &AtomicBool::new(true),
            |_| {},
            &Sources {
                manifest: &|_| Ok(m.clone()),
                fetch: &copy_fixture,
                verify: &ok_verify,
            },
        )
        .is_err()
    );
    assert_eq!(
        installed(&t.0, Target::Windows).unwrap().upload,
        version(1).upload
    );
    assert!(!root(&t.0).join("versions").join(version(2).upload).exists());
    assert!(staging_clean(&t.0));
}

#[test]
fn updates_carry_client_settings_and_prune_old_builds() {
    let t = temp();
    install_win(&t.0, &version(1), &ok_verify).unwrap();
    let first = installed(&t.0, Target::Windows).unwrap();
    let target = settings_file(&first.dir, Target::Windows);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "{\"Keep\":true}").unwrap();
    crate::performance::apply(&target, &crate::fastflags::performance(3, 1, 0)).unwrap();
    install_win(&t.0, &version(2), &ok_verify).unwrap();
    let second = installed(&t.0, Target::Windows).unwrap();
    let moved = settings_file(&second.dir, Target::Windows);
    let applied = json::parse(&fs::read_to_string(&moved).unwrap()).unwrap();
    assert_eq!(applied.get("DFIntTextureQualityOverride").u64(), Some(1));
    // The original-file backup follows the settings and still rolls back.
    crate::performance::rollback(&moved).unwrap();
    assert_eq!(fs::read_to_string(&moved).unwrap(), "{\"Keep\":true}");
    install_win(&t.0, &version(3), &ok_verify).unwrap();
    assert!(!first.dir.exists());
    assert!(second.dir.exists());
}

#[test]
fn mac_archive_installs_only_the_player_bundle() {
    let t = temp();
    assert!(
        install_with(
            &t.0,
            Target::Mac,
            &version(1),
            &AtomicBool::new(false),
            |_| {},
            &Sources {
                manifest: &|_| panic!("macOS has no package manifest"),
                fetch: &copy_fixture,
                verify: &ok_verify,
            },
        )
        .unwrap()
    );
    let i = installed(&t.0, Target::Mac).unwrap();
    assert!(executable(&i.dir, Target::Mac).is_file());
    assert!(!i.dir.join("__MACOSX").exists());
    // A Windows receipt check never accepts the macOS build.
    assert!(installed(&t.0, Target::Windows).is_none());
}

#[test]
fn version_service_and_launch_contracts() {
    let v = json::parse(r#"{"version":"0.746.0.7461267","clientVersionUpload":"version-f0ea5da9412f4e35","bootstrapperVersion":""}"#).unwrap();
    assert_eq!(
        parse_version(&v).unwrap().upload,
        "version-f0ea5da9412f4e35"
    );
    let mut bad = v.clone();
    bad.set("clientVersionUpload", "version-../../x");
    assert!(parse_version(&bad).is_err());
    assert_eq!(
        deep_link(1818, Some("4a2b6f1e-0000-4000-8000-000000000000")).unwrap(),
        "roblox://experiences/start?placeId=1818&gameInstanceId=4a2b6f1e-0000-4000-8000-000000000000"
    );
    assert!(deep_link(1818, Some("x&accessCode=1")).is_err());
    let t = temp();
    assert!(launch_plan(&t.0, Target::Windows, None, None).is_err());
    install_win(&t.0, &version(1), &ok_verify).unwrap();
    let plan = launch_plan(&t.0, Target::Windows, Some(1818), None).unwrap();
    assert_eq!(
        plan.args,
        [
            "--app",
            "--deeplink",
            "roblox://experiences/start?placeId=1818"
        ]
    );
    assert!(plan.tracked);
    assert_eq!(
        launch_plan(&t.0, Target::Windows, None, None).unwrap().args,
        ["--app"]
    );
}
