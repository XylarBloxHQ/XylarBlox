pub fn positive_limit(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<i32>()
        .ok()
        .filter(|&value| value > 0)
        .map(i64::from)
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub fn refresh_hz(millihertz: i32) -> Option<f64> {
    (millihertz > 0).then_some(f64::from(millihertz) / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates_and_refresh_units_are_validated() {
        for fps in [60, 120, 144, 165, 240] {
            assert_eq!(positive_limit(&fps.to_string()), Some(fps));
            assert_eq!(refresh_hz((fps * 1000) as i32), Some(fps as f64));
        }
        for value in ["0", "-1", "1.5", "2147483648", ""] {
            assert_eq!(positive_limit(value), None);
        }
        assert_eq!(refresh_hz(0), None);
        assert_eq!(refresh_hz(59940), Some(59.94));
    }
}
