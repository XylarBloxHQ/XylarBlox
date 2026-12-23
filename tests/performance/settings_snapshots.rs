#[allow(dead_code)]
#[path = "../../src/state/roblox_settings.rs"]
mod preferences;

use preferences::{RobloxSetting, RobloxSettings, SettingKind, SettingValue};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let mut values: BTreeMap<_, _> = (0..511)
        .map(|index| {
            (
                (format!("SyntheticSetting{index}"), SettingKind::Integer),
                SettingValue::Integer(index),
            )
        })
        .collect();
    values.insert(
        ("FramerateCap".into(), SettingKind::Integer),
        SettingValue::Integer(144),
    );
    let shared = RobloxSettings::Found(values.clone().into());
    let mut previous = Vec::new();
    let mut current = Vec::new();
    for iteration in 0..12 {
        let before = || {
            let started = Instant::now();
            for _ in 0..1000 {
                let snapshot = black_box(&values).clone();
                assert_eq!(
                    black_box(snapshot.get(&("FramerateCap".into(), SettingKind::Integer))),
                    Some(&SettingValue::Integer(144))
                );
            }
            started.elapsed().as_secs_f64() * 1000.0
        };
        let after = || {
            let started = Instant::now();
            for _ in 0..1000 {
                let snapshot = black_box(&shared).clone();
                assert_eq!(
                    black_box(snapshot.get(RobloxSetting::integer("FramerateCap"))),
                    Some(SettingValue::Integer(144))
                );
            }
            started.elapsed().as_secs_f64() * 1000.0
        };
        let (old, new) = if iteration % 2 == 0 {
            (before(), after())
        } else {
            let new = after();
            (before(), new)
        };
        if iteration != 0 {
            previous.push(old);
            current.push(new);
        }
    }
    previous.sort_by(f64::total_cmp);
    current.sort_by(f64::total_cmp);
    println!(
        "512 synthetic settings, 1000 snapshot/read/drop operations; median of 11 alternating runs"
    );
    println!(
        "previous: {:.3} ms ({:.3}..{:.3})",
        previous[5], previous[0], previous[10]
    );
    println!(
        "current: {:.3} ms ({:.3}..{:.3})",
        current[5], current[0], current[10]
    );
}
