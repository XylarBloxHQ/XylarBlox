use crate::state::{FastFlagValue, FastFlags};

#[cfg(target_os = "linux")]
pub use rosemary::{Tuning, fastest_useful_refresh_rate, without_renderer_flags};

pub const ULTRA_PERFORMANCE_FLAG_COUNT: usize = 13;

pub fn ultra_performance_flags() -> FastFlags {
    let mut flags = FastFlags::default();

    flags = flags
        .with(
            "DFFlagTextureQualityOverrideEnabled",
            Some(FastFlagValue::Toggle(true)),
        )
        .with(
            "DFIntTextureQualityOverride",
            Some(FastFlagValue::Number(1)),
        );

    for name in [
        "DFIntCSGLevelOfDetailSwitchingDistance",
        "DFIntCSGLevelOfDetailSwitchingDistanceL12",
        "DFIntCSGLevelOfDetailSwitchingDistanceL23",
        "DFIntCSGLevelOfDetailSwitchingDistanceL34",
    ] {
        flags = flags.with(name, Some(FastFlagValue::Number(0)));
    }

    flags = flags
        .with(
            "DFIntDebugFRMQualityLevelOverride",
            Some(FastFlagValue::Number(1)),
        )
        .with("FIntDebugForceMSAASamples", Some(FastFlagValue::Number(1)))
        .with("FIntFRMMaxGrassDistance", Some(FastFlagValue::Number(0)))
        .with("FIntFRMMinGrassDistance", Some(FastFlagValue::Number(0)))
        .with(
            "FIntGrassMovementReducedMotionFactor",
            Some(FastFlagValue::Number(0)),
        )
        .with(
            "DFFlagDebugPauseVoxelizer",
            Some(FastFlagValue::Toggle(true)),
        )
        .with("FFlagDebugSkyGray", Some(FastFlagValue::Toggle(true)));

    flags
}

pub fn apply_ultra_performance(flags: FastFlags) -> FastFlags {
    let mut merged = flags;
    for (name, value) in ultra_performance_flags().0 {
        merged.0.insert(name, value);
    }
    merged
}

pub fn log_line() -> String {
    format!(
        "Ultra Performance preset active: {ULTRA_PERFORMANCE_FLAG_COUNT} aggressive allowlisted FastFlags override conflicting settings"
    )
}

#[cfg(target_os = "linux")]
mod rosemary {
    use crate::state::FastFlags;

    const FEWEST_CORES_FOR_LONG_SPINS: usize = 6;
    const LONG_SPINS: &str = "10000";
    const FASTEST_USEFUL_REFRESH_RATE: u32 = 4000;
    const RENDERER_FLAGS: [&str; 4] = [
        "FFlagDebugGraphicsPreferOpenGL",
        "FFlagDebugGraphicsPreferVulkan",
        "FFlagDebugGraphicsPreferD3D11",
        "FFlagDebugGraphicsDisableMetal",
    ];

    pub struct Tuning {
        pub boost: bool,
        pub usable_cores: usize,
    }

    impl Tuning {
        pub fn environment(&self) -> Vec<(&'static str, String)> {
            let mut environment = Vec::new();
            if self.boost && self.usable_cores >= FEWEST_CORES_FOR_LONG_SPINS {
                environment.push(("ROSEMARY_ULOCK_SPINS", LONG_SPINS.to_owned()));
            }
            environment
        }
    }

    pub fn fastest_useful_refresh_rate(rate: u32) -> u32 {
        rate.min(FASTEST_USEFUL_REFRESH_RATE)
    }

    pub fn without_renderer_flags(mut flags: FastFlags) -> (FastFlags, Vec<&'static str>) {
        let removed = RENDERER_FLAGS
            .into_iter()
            .filter(|name| flags.0.remove(*name).is_some())
            .collect();
        (flags, removed)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::state::FastFlagValue;

        fn names(boost: bool, usable_cores: usize) -> Vec<&'static str> {
            Tuning {
                boost,
                usable_cores,
            }
            .environment()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
        }

        #[test]
        fn long_spins_need_the_boost_and_enough_cores() {
            assert_eq!(names(true, 6), ["ROSEMARY_ULOCK_SPINS"]);
            assert!(names(true, 5).is_empty());
            assert!(names(false, 16).is_empty());
        }

        #[test]
        fn only_renderer_flags_are_removed() {
            let flags = FastFlags::default()
                .with(
                    "FFlagDebugGraphicsPreferOpenGL",
                    Some(FastFlagValue::Toggle(true)),
                )
                .with("FFlagDebugSkyGray", Some(FastFlagValue::Toggle(true)));
            let (flags, removed) = without_renderer_flags(flags);
            assert_eq!(removed, ["FFlagDebugGraphicsPreferOpenGL"]);
            assert_eq!(flags.0.len(), 1);
            assert!(flags.get("FFlagDebugSkyGray").is_some());
        }

        #[test]
        fn unlimited_caps_become_a_rate_displays_can_schedule() {
            assert_eq!(fastest_useful_refresh_rate(99_999), 4000);
            assert_eq!(fastest_useful_refresh_rate(165), 165);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_has_every_advertised_flag() {
        let flags = ultra_performance_flags();
        assert_eq!(flags.0.len(), ULTRA_PERFORMANCE_FLAG_COUNT);
        assert_eq!(
            flags.get("DFIntDebugFRMQualityLevelOverride"),
            Some(FastFlagValue::Number(1))
        );
        assert_eq!(
            flags.get("DFFlagTextureQualityOverrideEnabled"),
            Some(FastFlagValue::Toggle(true))
        );
        assert_eq!(
            flags.get("FIntDebugForceMSAASamples"),
            Some(FastFlagValue::Number(1))
        );
        assert_eq!(
            flags.get("DFFlagDebugPauseVoxelizer"),
            Some(FastFlagValue::Toggle(true))
        );
    }

    #[test]
    fn preset_wins_over_conflicting_user_flags() {
        let user = FastFlags::default()
            .with(
                "DFIntTextureQualityOverride",
                Some(FastFlagValue::Number(3)),
            )
            .with("MyOwnFlag", Some(FastFlagValue::Number(7)));

        let merged = apply_ultra_performance(user);

        assert_eq!(
            merged.get("DFIntTextureQualityOverride"),
            Some(FastFlagValue::Number(1))
        );
        assert_eq!(merged.get("MyOwnFlag"), Some(FastFlagValue::Number(7)));
    }

    #[test]
    fn preset_uses_only_allowlisted_names() {
        let allowed = [
            "DFFlagTextureQualityOverrideEnabled",
            "DFIntTextureQualityOverride",
            "DFIntCSGLevelOfDetailSwitchingDistance",
            "DFIntCSGLevelOfDetailSwitchingDistanceL12",
            "DFIntCSGLevelOfDetailSwitchingDistanceL23",
            "DFIntCSGLevelOfDetailSwitchingDistanceL34",
            "DFIntDebugFRMQualityLevelOverride",
            "FIntDebugForceMSAASamples",
            "FIntFRMMaxGrassDistance",
            "FIntFRMMinGrassDistance",
            "FIntGrassMovementReducedMotionFactor",
            "DFFlagDebugPauseVoxelizer",
            "FFlagDebugSkyGray",
        ];
        for name in ultra_performance_flags().0.keys() {
            assert!(
                allowed.contains(&name.as_str()),
                "{name} is not allowlisted"
            );
        }
    }
}
