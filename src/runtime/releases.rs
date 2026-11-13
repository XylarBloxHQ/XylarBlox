//! Release metadata policy for the single Linux engine: narezy/MacOBlox.
use crate::{Result, json::Value};

pub const ID: &str = "macoblox";
pub const REPOSITORY: &str = "narezy/MacOBlox";
const EXTENSION: &str = ".flatpak";

#[derive(Clone, Debug)]
pub struct Artifact {
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub artifact: Artifact,
}
impl Release {
    pub fn value(&self) -> Value {
        use crate::json::obj;
        obj([
            ("tag_name", self.version.clone().into()),
            ("html_url", self.page.clone().into()),
            (
                "assets",
                vec![obj([
                    ("name", self.artifact.name.clone().into()),
                    ("browser_download_url", self.artifact.url.clone().into()),
                    ("size", self.artifact.bytes.into()),
                    ("digest", format!("sha256:{}", self.artifact.sha256).into()),
                ])]
                .into(),
            ),
        ])
    }
}
pub fn valid_digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn select(v: &Value, arch: &str) -> Result<Release> {
    if arch != "x86_64" {
        return Err(format!(
            "MacOBlox publishes its Darling engine for x86_64 Linux only; this computer is {arch}"
        ));
    }
    if v.get("draft").boolean() == Some(true) || v.get("prerelease").boolean() == Some(true) {
        return Err("A stable published release is required".into());
    }
    let version = v.get("tag_name").str();
    if version.is_empty()
        || version.len() > 100
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("Release has no safe version identifier".into());
    }
    let prefix = format!("https://github.com/{REPOSITORY}/releases/");
    let page = v.get("html_url").str();
    if !page.starts_with(&prefix) {
        return Err("Release publisher does not match the expected upstream".into());
    }
    let candidates: Vec<_> = v
        .get("assets")
        .array()
        .iter()
        .filter(|a| {
            let name = a.get("name").str();
            let lower = name.to_ascii_lowercase();
            name.ends_with(EXTENSION) && !lower.contains("debug") && lower.contains("x86_64")
        })
        .collect();
    if candidates.len() != 1 {
        return Err(format!(
            "Expected one {EXTENSION} {arch} artifact; upstream supplied {}. Review its release page.",
            candidates.len()
        ));
    }
    let a = candidates[0];
    let name = a.get("name").str();
    let url = a.get("browser_download_url").str();
    if name.contains(['/', '\\'])
        || !url.starts_with(&format!("{prefix}download/{version}/"))
        || url.chars().any(char::is_control)
    {
        return Err("Artifact URL or filename has an unexpected origin".into());
    }
    let bytes = a
        .get("size")
        .u64()
        .filter(|n| *n > 0 && *n <= 2 * 1024 * 1024 * 1024)
        .ok_or("Artifact size is missing or outside the 2 GiB limit")?;
    let digest = a
        .get("digest")
        .str()
        .strip_prefix("sha256:")
        .filter(|d| valid_digest(d))
        .ok_or("Upstream did not publish a usable SHA-256 digest. Installation is blocked; no unverifiable artifact will be executed.")?;
    Ok(Release {
        version: version.into(),
        page: page.into(),
        artifact: Artifact {
            name: name.into(),
            url: url.into(),
            bytes,
            sha256: digest.to_ascii_lowercase(),
        },
    })
}
pub fn latest() -> Result<Release> {
    let v = crate::net::json_request(
        &format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"),
        None,
    )?;
    select(&v, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        crate::json::parse(&format!(r#"{{"tag_name":"v0.13","html_url":"https://github.com/narezy/MacOBlox/releases/tag/v0.13","assets":[{{"name":"MacOBlox-0.13-x86_64.flatpak","browser_download_url":"https://github.com/narezy/MacOBlox/releases/download/v0.13/MacOBlox-0.13-x86_64.flatpak","size":123,"digest":"sha256:{}"}}]}}"#,"a".repeat(64))).unwrap()
    }
    #[test]
    fn selects_exact_publisher_architecture_and_digest() {
        let v = fixture();
        assert_eq!(select(&v, "x86_64").unwrap().artifact.bytes, 123);
        assert!(select(&v, "aarch64").is_err());
        let mut other = v.clone();
        other.set(
            "html_url",
            "https://github.com/someone/MacOBlox/releases/tag/v0.13",
        );
        assert!(select(&other, "x86_64").is_err());
    }
    #[test]
    fn rejects_missing_digest_and_ambiguous_assets() {
        let mut v = fixture();
        let mut a = v.get("assets").array()[0].clone();
        a.remove("digest");
        v.set("assets", vec![a]);
        assert!(select(&v, "x86_64").is_err());
        let mut v = fixture();
        let a = v.get("assets").array()[0].clone();
        v.set("assets", vec![a.clone(), a]);
        assert!(select(&v, "x86_64").is_err());
        let mut v = fixture();
        v.set("prerelease", true);
        assert!(select(&v, "x86_64").is_err());
    }
}
