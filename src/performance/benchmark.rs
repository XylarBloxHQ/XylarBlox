use crate::{
    Result,
    json::{Value, obj},
};

#[derive(Clone, Debug)]
pub struct Stats {
    pub frames: usize,
    pub seconds: f64,
    pub average_fps: f64,
    pub low_one_percent: f64,
    pub p99_ms: f64,
}
impl Stats {
    pub fn value(&self) -> Value {
        obj([
            ("frames", self.frames.into()),
            ("seconds", format!("{:.2}", self.seconds).into()),
            ("averageFps", format!("{:.2}", self.average_fps).into()),
            (
                "onePercentLow",
                format!("{:.2}", self.low_one_percent).into(),
            ),
            ("p99Ms", format!("{:.3}", self.p99_ms).into()),
        ])
    }
}
pub fn stats(samples: &[f64]) -> Result<Stats> {
    if samples.len() < 60
        || samples
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.0 || *v > 60000.0)
    {
        return Err(
            "Need at least 60 positive, finite frame times (milliseconds, max 60000)".into(),
        );
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let seconds = samples.iter().sum::<f64>() / 1000.0;
    let slow = sorted.len().div_ceil(100);
    let tail = sorted[sorted.len() - slow..].iter().sum::<f64>() / slow as f64;
    let p99 = sorted[(sorted.len() * 99)
        .div_ceil(100)
        .saturating_sub(1)
        .min(sorted.len() - 1)];
    Ok(Stats {
        frames: samples.len(),
        seconds,
        average_fps: samples.len() as f64 / seconds,
        low_one_percent: 1000.0 / tail,
        p99_ms: p99,
    })
}
fn cells(line: &str) -> Result<Vec<String>> {
    let mut cells = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.trim_end_matches('\r').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                cells.push(field.trim().to_string());
                field.clear();
            }
            _ => field.push(c),
        }
    }
    if quoted {
        return Err("Unterminated CSV quote".into());
    }
    cells.push(field.trim().to_string());
    Ok(cells)
}
/// PresentMon: msBetweenPresents; MangoHud: frametime; our portable format:
/// frame_time_ms. An FPS column is intentionally not treated as a frame time.
pub fn parse_csv(text: &str) -> Result<Vec<f64>> {
    if text.len() > 16 * 1024 * 1024 {
        return Err("CSV exceeds 16 MiB".into());
    }
    let mut header = None;
    let mut samples = vec![];
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let row = cells(line)?;
        if header.is_none() {
            header = row.iter().position(|s| {
                matches!(
                    s.trim_start_matches('\u{feff}')
                        .to_ascii_lowercase()
                        .as_str(),
                    "frame_time_ms" | "frametime" | "frametime(ms)" | "msbetweenpresents"
                )
            });
            continue;
        }
        let cell = row
            .get(header.unwrap())
            .ok_or_else(|| format!("Missing frame time on CSV line {}", index + 1))?;
        let n: f64 = cell
            .parse()
            .map_err(|_| format!("Invalid frame time on line {}", index + 1))?;
        samples.push(n);
        if samples.len() > 1_000_000 {
            return Err("Too many frame samples".into());
        }
    }
    if header.is_none() {
        return Err("CSV needs frame_time_ms, frametime, or msBetweenPresents header".into());
    }
    stats(&samples)?;
    Ok(samples)
}
pub fn compare(a: &Value, b: &Value) -> Result<Value> {
    if a.get("conditions").str().is_empty() || a.get("conditions") != b.get("conditions") {
        return Err("Conditions differ: use the same hardware, drivers, client, runtime, scene, resolution and graphics settings, changing only the variable under test".into());
    }
    let number = |v: &Value, k: &str| {
        v.get(k)
            .str()
            .parse::<f64>()
            .map_err(|_| format!("Invalid benchmark {k}"))
    };
    let sa = number(a, "seconds")?;
    let sb = number(b, "seconds")?;
    if !sa.is_finite() || !sb.is_finite() || sa <= 0.0 || sb <= 0.0 || (sa - sb).abs() / sa > 0.10 {
        return Err("Captures need durations within 10%".into());
    }
    let avg = number(a, "averageFps")?;
    let next = number(b, "averageFps")?;
    if !avg.is_finite() || !next.is_finite() || avg <= 0.0 || next <= 0.0 {
        return Err("Invalid benchmark FPS".into());
    }
    Ok(obj([("change",format!("{:+.2}%",(next/avg-1.0)*100.0).into()),("baseline",a.get("name").clone()),("candidate",b.get("name").clone()),("note","Measured capture comparison. Repeat equivalent runs; a single pair does not establish causation.".into())]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn computes_from_frame_times_not_average_of_fps() {
        let mut samples = vec![10.0; 99];
        samples.push(100.0);
        let s = stats(&samples).unwrap();
        assert!((s.average_fps - 100_000.0 / 1090.0).abs() < 0.001);
        assert_eq!(s.low_one_percent, 10.0);
        assert_eq!(s.p99_ms, 10.0);
    }
    #[test]
    fn csv_rejects_nan_and_fps() {
        assert!(parse_csv("fps\n60\n").is_err());
        let csv = format!("frame_time_ms\n{}", "16.6667\n".repeat(60));
        assert_eq!(parse_csv(&csv).unwrap().len(), 60);
        assert!(parse_csv(&(csv + "NaN\n")).is_err());
    }
    #[test]
    fn refuses_unmatched_conditions() {
        let mut a = obj([
            ("conditions", "a".into()),
            ("seconds", "10".into()),
            ("averageFps", "60".into()),
        ]);
        let b = a.clone();
        a.set("conditions", "b");
        assert!(compare(&a, &b).is_err());
    }
}
