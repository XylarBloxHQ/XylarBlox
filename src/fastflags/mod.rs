use crate::{
    Result,
    json::{Value, obj},
};

pub const POLICY_URL: &str = "https://devforum.roblox.com/t/3966569";
/// Conservative subset of Roblox's published local allowlist. We deliberately
/// exclude renderer switches and experimental flags. Upstream may remove keys.
const INTS: &[(&str, u64, u64)] = &[
    ("DFIntTextureQualityOverride", 0, 3),
    ("DFIntDebugFRMQualityLevelOverride", 1, 21),
    ("FIntDebugForceMSAASamples", 0, 8),
    ("FIntFRMMaxGrassDistance", 0, 1000),
    ("FIntFRMMinGrassDistance", 0, 1000),
    ("DFIntCSGLevelOfDetailSwitchingDistance", 0, 1000),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL12", 0, 1000),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL23", 0, 1000),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL34", 0, 1000),
    ("FIntGrassMovementReducedMotionFactor", 0, 100),
];
const BOOLS: &[&str] = &[
    "DFFlagTextureQualityOverrideEnabled",
    "FFlagHandleAltEnterFullscreenManually",
    "DFFlagDisableDPIScale",
];

pub fn validate(v: &Value) -> Result<()> {
    let o = v.object().ok_or("FastFlags must be a flat JSON object")?;
    if o.len() > 32 {
        return Err("Too many FastFlags".into());
    }
    for (key, value) in o {
        if let Some((_, lo, hi)) = INTS.iter().find(|(k, _, _)| key == k) {
            let n = value
                .u64()
                .ok_or_else(|| format!("{key} needs a JSON integer"))?;
            if n < *lo || n > *hi {
                return Err(format!("{key} must be between {lo} and {hi}"));
            }
            if key == "FIntDebugForceMSAASamples" && ![0, 1, 2, 4, 8].contains(&n) {
                return Err("MSAA samples must be 0, 1, 2, 4 or 8".into());
            }
        } else if BOOLS.contains(&key.as_str()) {
            if value.boolean().is_none() {
                return Err(format!("{key} needs a JSON boolean"));
            }
        } else {
            return Err(format!(
                "{key} is not in XylarBlox's supported subset. See {POLICY_URL}"
            ));
        }
    }
    if let (Some(min), Some(max)) = (
        v.get("FIntFRMMinGrassDistance").u64(),
        v.get("FIntFRMMaxGrassDistance").u64(),
    ) && min > max
    {
        return Err("Minimum grass distance exceeds maximum".into());
    }
    Ok(())
}
pub fn performance(quality: u64, texture: u64, msaa: u64) -> Value {
    obj([
        ("DFFlagTextureQualityOverrideEnabled", true.into()),
        ("DFIntTextureQualityOverride", texture.into()),
        ("DFIntDebugFRMQualityLevelOverride", quality.into()),
        ("FIntDebugForceMSAASamples", msaa.into()),
    ])
}
pub fn catalog() -> Value {
    let mut a: Vec<_> = INTS
        .iter()
        .map(|(name, min, max)| {
            obj([
                ("name", (*name).into()),
                ("type", "integer".into()),
                ("range", format!("{min}–{max}").into()),
            ])
        })
        .collect();
    a.extend(BOOLS.iter().map(|name| {
        obj([
            ("name", (*name).into()),
            ("type", "boolean".into()),
            ("range", "true / false".into()),
        ])
    }));
    Value::Array(a)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flag_policy() {
        assert!(validate(&performance(3, 1, 0)).is_ok());
        assert!(validate(&obj([("DFIntTaskSchedulerTargetFps", 9999u64.into())])).is_err());
        assert!(validate(&obj([("DFIntTextureQualityOverride", "1".into())])).is_err());
        assert!(validate(&obj([("CordialFrameRateLimit", 120u64.into())])).is_err());
    }
}
