use crate::{
    Result,
    json::{Value, obj},
    roblox,
};
pub fn valid_repo(repo: &str) -> bool {
    let parts: Vec<_> = repo.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.len() <= 100
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
}
pub fn check(repo: &str) -> Result<Value> {
    if !valid_repo(repo) {
        return Err("Configure the actual release repository as owner/name in Settings".into());
    }
    let v = roblox::http(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        None,
    )?;
    let tag = v.get("tag_name").str();
    let url = v.get("html_url").str();
    if tag.is_empty() || !url.starts_with(&format!("https://github.com/{repo}/releases/")) {
        return Err("Release response has no valid release URL".into());
    }
    let current = env!("CARGO_PKG_VERSION");
    let latest = tag.trim_start_matches('v');
    Ok(obj([("current",current.into()),("latest",tag.into()),("different",(latest!=current).into()),("url",url.into()),("note","Release available for review. Installation is manual; no unsigned executable is applied.".into())]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_repository() {
        assert!(valid_repo("xylar/XylarBlox"));
        for s in ["../evil", "a/b/c", "https://example.com", "a/b?x"] {
            assert!(!valid_repo(s));
        }
    }
}
