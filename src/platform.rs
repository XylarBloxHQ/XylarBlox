#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Features {
    pub rosemary: bool,
    pub native_player: bool,
}

pub const FEATURES: Features = Features {
    rosemary: cfg!(target_os = "linux"),
    native_player: cfg!(any(target_os = "macos", target_os = "windows")),
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_player_and_rosemary_use_distinct_backends() {
        assert_eq!(FEATURES.rosemary, cfg!(target_os = "linux"));
        assert_eq!(
            FEATURES.native_player,
            cfg!(any(target_os = "macos", target_os = "windows"))
        );
        const {
            assert!(!(FEATURES.rosemary && FEATURES.native_player));
        }
    }
}
