//! Real local filesystem and child-process tests. Runtime test doubles verify
//! our contract; they do not claim that a Roblox game ran.
use std::{fs, path::PathBuf};
use xylarblox::{
    core::{App, unique},
    json::{Value, obj},
};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("xylar-flow-{}", unique()));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn send(app: &mut App, action: &str, p: Value) {
    app.dispatch(action, p);
    assert!(!app.error, "{action}: {}", app.message);
}

#[test]
fn profile_apply_balanced_and_rollback_use_the_selected_target() {
    let tmp = Scratch::new();
    let target = tmp.0.join("ClientAppSettings.json");
    let original = "{\n\"ExternalSetting\":true\n}\n";
    fs::write(&target, original).unwrap();
    let mut app = App::new(tmp.0.join("data")).unwrap();
    send(
        &mut app,
        "settings",
        obj([(
            "settingsTarget",
            target.to_string_lossy().into_owned().into(),
        )]),
    );
    send(
        &mut app,
        "performance",
        obj([
            ("profile", "Performance".into()),
            ("quality", 7u64.into()),
            ("texture", 2u64.into()),
            ("msaa", 2u64.into()),
        ]),
    );
    send(&mut app, "applyFlags", obj([]));
    let applied = xylarblox::json::parse(&fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(applied.get("DFIntTextureQualityOverride").u64(), Some(1));
    assert_eq!(applied.get("ExternalSetting").boolean(), Some(true));
    send(&mut app, "rollbackFlags", obj([]));
    assert_eq!(fs::read_to_string(&target).unwrap(), original);
}

#[test]
fn imported_benchmarks_are_persistent_and_comparison_checks_equivalence() {
    let tmp = Scratch::new();
    let a = tmp.0.join("a.csv");
    let b = tmp.0.join("b.csv");
    fs::write(&a, format!("frame_time_ms\n{}", "10\n".repeat(120))).unwrap();
    fs::write(&b, format!("frame_time_ms\n{}", "9.5\n".repeat(120))).unwrap();
    let data = tmp.0.join("data");
    let mut app = App::new(data.clone()).unwrap();
    for (path, name) in [(&a, "baseline"), (&b, "candidate")] {
        send(
            &mut app,
            "importBenchmark",
            obj([
                ("path", path.to_string_lossy().into_owned().into()),
                ("name", name.into()),
                (
                    "conditions",
                    "Test CPU / GPU / driver / client / runtime / scene / resolution".into(),
                ),
            ]),
        );
    }
    let all = app.config.get("benchmarks").array();
    let ids = (all[0].get("id").clone(), all[1].get("id").clone());
    send(
        &mut app,
        "compareBenchmarks",
        obj([("baseline", ids.0), ("candidate", ids.1)]),
    );
    assert_eq!(app.comparison.get("change").str(), "+5.26%");
    assert_eq!(
        App::new(data)
            .unwrap()
            .config
            .get("benchmarks")
            .array()
            .len(),
        2
    );
}

#[test]
fn corrupt_backup_cannot_overwrite_client_settings() {
    let tmp = Scratch::new();
    let path = tmp.0.join("ClientAppSettings.json");
    fs::write(&path, "{\"Keep\":true}").unwrap();
    fs::write(
        path.with_extension("json.xylar-backup"),
        "{\"existed\":false,\"target\":\"/other/ClientAppSettings.json\",\"original\":\"\"}",
    )
    .unwrap();
    assert!(xylarblox::performance::rollback(&path).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "{\"Keep\":true}");
}

#[test]
fn launch_without_roblox_explains_setup_and_never_spawns() {
    let tmp = Scratch::new();
    let mut app = App::new(tmp.0.join("data")).unwrap();
    app.dispatch("launch", obj([("place", "1818&bad=1".into())]));
    assert!(app.error);
    app.dispatch("launch", obj([("place", "1818".into())]));
    assert!(app.error);
    assert!(app.message.contains("Install Roblox"), "{}", app.message);
    app.dispatch("openRuntime", obj([]));
    assert!(app.error);
    assert_eq!(app.sessions.active(), 0);
    // Without an installed client there is no settings file to write.
    app.dispatch("applyFlags", obj([]));
    assert!(app.error);
}

#[test]
fn saved_experiences_can_be_removed_with_their_favorite() {
    let tmp = Scratch::new();
    let data = tmp.0.join("data");
    let mut settings = xylarblox::core::defaults();
    settings.set(
        "games",
        vec![obj([
            ("placeId", "1818".into()),
            ("name", "Test place".into()),
        ])],
    );
    settings.set("favorites", vec![Value::from("1818")]);
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("settings.json"), settings.stringify()).unwrap();
    let mut app = App::new(data).unwrap();
    send(&mut app, "unsaveGame", obj([("id", "1818".into())]));
    assert!(app.config.get("games").array().is_empty());
    assert!(app.config.get("favorites").array().is_empty());
    app.dispatch("unsaveGame", obj([("id", "../1".into())]));
    assert!(app.error);
}
