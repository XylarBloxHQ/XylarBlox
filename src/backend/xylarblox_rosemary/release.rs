use crate::backend::req_agent::get_json;
use crate::backend::updater::version::Version;
use anyhow::ensure;
use serde::Deserialize;
use std::env::consts::ARCH;

const RELEASES_URLS: [&str; 2] = [
    "https://api.github.com/repos/XylarBloxHQ/rosemary-xbhq/releases?per_page=30",
    "https://api.github.com/repos/QuadraHQ/rosemary-fork/releases?per_page=30",
];
const XYLARBLOX_BUILD_MARKERS: [&str; 3] = ["-xbhq.", "-xylarblox.", "-quadra."];
const ARCHIVE_PREFIX: &str = "rosemary-steam-tool-";
const ARCHIVE_EXTENSIONS_SMALLEST_FIRST: [&str; 2] = [".tar.zst", ".tar.gz"];
const CHECKSUMS_NAME: &str = "SHA256SUMS";

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosemaryRelease {
    pub version: String,
    pub archive_name: String,
    pub archive_url: String,
    pub checksums_url: String,
}

pub fn newest() -> anyhow::Result<Option<RosemaryRelease>> {
    newest_from(&RELEASES_URLS, get_json)
}

pub fn newest_after(current: &str) -> anyhow::Result<Option<RosemaryRelease>> {
    let Some(current) = Version::parse(current) else {
        return Ok(None);
    };
    Ok(newest()?.filter(|release| release.is_newer_than(&current)))
}

impl RosemaryRelease {
    fn is_newer_than(&self, current: &Version) -> bool {
        Version::parse(&self.version).is_some_and(|version| version > *current)
    }
}

fn newest_from(
    sources: &[&str],
    fetch: impl Fn(&str) -> anyhow::Result<Vec<GithubRelease>>,
) -> anyhow::Result<Option<RosemaryRelease>> {
    let mut errors = Vec::new();
    for source in sources {
        match fetch(source).map(|releases| newest_in(releases, ARCH)) {
            Ok(Some(newest)) => return Ok(Some(newest)),
            Ok(None) => {}
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    ensure!(errors.len() < sources.len(), "{}", errors.join("; "));
    Ok(None)
}

fn newest_in(releases: Vec<GithubRelease>, architecture: &str) -> Option<RosemaryRelease> {
    releases
        .into_iter()
        .filter(|release| {
            !release.draft
                && !release.prerelease
                && XYLARBLOX_BUILD_MARKERS
                    .iter()
                    .any(|marker| release.tag_name.contains(marker))
        })
        .filter_map(|release| {
            let version = Version::parse(&release.tag_name)?;
            Some((version, release_of(release, architecture)?))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, release)| release)
}

fn release_of(release: GithubRelease, architecture: &str) -> Option<RosemaryRelease> {
    let checksums_url = release
        .assets
        .iter()
        .find(|asset| asset.name == CHECKSUMS_NAME)?
        .browser_download_url
        .clone();
    let archive = ARCHIVE_EXTENSIONS_SMALLEST_FIRST
        .iter()
        .find_map(|extension| {
            let suffix = format!("-{architecture}{extension}");
            release.assets.iter().find(|asset| {
                asset.name.starts_with(ARCHIVE_PREFIX) && asset.name.ends_with(&suffix)
            })
        })?;

    Some(RosemaryRelease {
        archive_name: archive.name.clone(),
        archive_url: archive.browser_download_url.clone(),
        version: release.tag_name,
        checksums_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    fn asset(name: &str) -> GithubAsset {
        GithubAsset {
            name: name.to_owned(),
            browser_download_url: format!("https://example/{name}"),
        }
    }

    fn release(tag: &str, prerelease: bool, assets: Vec<GithubAsset>) -> GithubRelease {
        GithubRelease {
            tag_name: tag.to_owned(),
            draft: false,
            prerelease,
            assets,
        }
    }

    fn build_with(tag: &str, archive_endings: &[&str]) -> GithubRelease {
        let version = tag.trim_start_matches('v');
        let assets = std::iter::once(asset(CHECKSUMS_NAME))
            .chain(
                archive_endings
                    .iter()
                    .map(|ending| asset(&format!("rosemary-steam-tool-{version}-{ending}"))),
            )
            .collect();
        release(tag, false, assets)
    }

    fn xylarblox_build(tag: &str) -> GithubRelease {
        build_with(
            tag,
            &[
                "aarch64.tar.gz",
                "aarch64.tar.zst",
                "x86_64.tar.gz",
                "x86_64.tar.zst",
            ],
        )
    }

    fn newest_tag(releases: Vec<GithubRelease>) -> Option<String> {
        newest_in(releases, "x86_64").map(|release| release.version)
    }

    #[test]
    fn picks_the_highest_xylarblox_build() {
        let releases = vec![
            xylarblox_build("v0.5.0-xylarblox.3"),
            xylarblox_build("v0.6.0-xylarblox.1"),
            xylarblox_build("v0.5.0-xylarblox.10"),
        ];
        let newest = newest_in(releases, "x86_64").unwrap();
        assert_eq!(newest.version, "v0.6.0-xylarblox.1");
        assert_eq!(newest.checksums_url, "https://example/SHA256SUMS");
    }

    #[test]
    fn numbers_builds_numerically() {
        let releases = vec![
            xylarblox_build("v0.6.2-xbhq.9"),
            xylarblox_build("v0.6.2-xbhq.10"),
        ];
        assert_eq!(newest_tag(releases).as_deref(), Some("v0.6.2-xbhq.10"));
    }

    #[test]
    fn picks_the_smallest_archive_for_the_architecture() {
        for architecture in ["x86_64", "aarch64"] {
            let newest = newest_in(vec![xylarblox_build("v0.6.2-xbhq.1")], architecture).unwrap();
            assert_eq!(
                newest.archive_name,
                format!("rosemary-steam-tool-0.6.2-xbhq.1-{architecture}.tar.zst")
            );
            assert_eq!(
                newest.archive_url,
                format!("https://example/{}", newest.archive_name)
            );
        }
    }

    #[test]
    fn accepts_gzip_when_a_build_has_no_zstd_archive() {
        let releases = vec![build_with("v0.6.2-xbhq.1", &["x86_64.tar.gz"])];
        assert_eq!(
            newest_in(releases, "x86_64").unwrap().archive_name,
            "rosemary-steam-tool-0.6.2-xbhq.1-x86_64.tar.gz"
        );
    }

    #[test]
    fn skips_builds_for_other_architectures() {
        let releases = vec![
            build_with("v0.6.2-xbhq.2", &["aarch64.tar.zst"]),
            xylarblox_build("v0.6.2-xbhq.1"),
        ];
        assert_eq!(newest_tag(releases).as_deref(), Some("v0.6.2-xbhq.1"));
    }

    #[test]
    fn tries_the_renamed_fork_before_the_legacy_one() {
        assert!(RELEASES_URLS[0].contains("/XylarBloxHQ/rosemary-xbhq/"));
        assert!(RELEASES_URLS[1].contains("/QuadraHQ/rosemary-fork/"));

        let newest = newest_from(&["renamed", "legacy"], |source| match source {
            "renamed" => Ok(vec![xylarblox_build("v0.6.2-xbhq.1")]),
            _ => bail!("the legacy fork shouldn't be asked"),
        });
        assert_eq!(newest.unwrap().unwrap().version, "v0.6.2-xbhq.1");
    }

    #[test]
    fn uses_the_legacy_fork_until_the_renamed_one_has_a_build() {
        let unusable_answers: [fn() -> anyhow::Result<Vec<GithubRelease>>; 3] = [
            || Ok(Vec::new()),
            || Ok(vec![release("v0.6.2-xbhq.1", false, Vec::new())]),
            || bail!("http status: 404"),
        ];
        for unusable_answer in unusable_answers {
            let newest = newest_from(&["renamed", "legacy"], |source| match source {
                "renamed" => unusable_answer(),
                _ => Ok(vec![xylarblox_build("v0.6.1-quadra.3")]),
            });
            assert_eq!(newest.unwrap().unwrap().version, "v0.6.1-quadra.3");
        }
    }

    #[test]
    fn fails_only_when_no_source_answers() {
        assert!(newest_from(&["renamed", "legacy"], |_| bail!("offline")).is_err());
        let one_answered = newest_from(&["renamed", "legacy"], |source| match source {
            "renamed" => bail!("http status: 404"),
            _ => Ok(Vec::new()),
        });
        assert_eq!(one_answered.unwrap(), None);
    }

    #[test]
    fn ignores_upstream_tags_prereleases_and_builds_without_checksums() {
        let mut prerelease = xylarblox_build("v0.7.0-xbhq.1");
        prerelease.prerelease = true;
        let mut draft = xylarblox_build("v0.7.0-xbhq.2");
        draft.draft = true;
        let unverifiable = release(
            "v0.8.0-xbhq.1",
            false,
            vec![asset("rosemary-steam-tool-0.8.0-xbhq.1-x86_64.tar.gz")],
        );
        let releases = vec![xylarblox_build("v0.9.0"), prerelease, draft, unverifiable];
        assert_eq!(newest_tag(releases), None);
    }

    #[test]
    fn only_higher_versions_are_updates() {
        let newest = newest_in(vec![xylarblox_build("v0.6.2-xbhq.1")], "x86_64").unwrap();
        let is_update_from = |current| newest.is_newer_than(&Version::parse(current).unwrap());
        assert!(is_update_from("v0.6.1-quadra.3"));
        assert!(!is_update_from("v0.6.2-xbhq.1"));
        assert!(!is_update_from("v0.6.2-xbhq.2"));
    }
}
