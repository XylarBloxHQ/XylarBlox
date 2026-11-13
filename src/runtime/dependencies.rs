use crate::{
    Result,
    json::{Value, obj},
    platform,
};
use std::path::PathBuf;
pub fn flatpak_command(distro: &str) -> Option<(&'static str, Vec<String>)> {
    let words: &[&str] = match distro {
        "ubuntu" | "debian" | "linuxmint" => &["apt-get", "install", "--yes", "flatpak"],
        "fedora" => &["dnf", "install", "--assumeyes", "flatpak"],
        "arch" | "manjaro" | "endeavouros" => {
            &["pacman", "-S", "--needed", "--noconfirm", "flatpak"]
        }
        "gentoo" => &["emerge", "--oneshot", "sys-apps/flatpak"],
        _ => return None,
    };
    Some((words[0], words[1..].iter().map(|s| (*s).into()).collect()))
}
pub fn plan() -> Result<(PathBuf, Vec<String>)> {
    let os = std::fs::read_to_string("/etc/os-release").map_err(|e| e.to_string())?;
    let distro = os
        .lines()
        .find_map(|s| s.strip_prefix("ID="))
        .unwrap_or("")
        .trim_matches(['\'', '"']);
    let (program, mut args) = flatpak_command(distro)
        .ok_or("Install Flatpak using your distribution's package manager")?;
    let command = platform::find(program).ok_or_else(|| format!("{program} was not found"))?;
    args.insert(0, command.to_string_lossy().into_owned());
    Ok((
        platform::find("pkexec").ok_or("pkexec is unavailable; install Flatpak from a terminal")?,
        args,
    ))
}
pub fn value() -> Value {
    let command = plan();
    obj([
        ("flatpak", platform::find("flatpak").is_some().into()),
        ("curl", platform::find("curl").is_some().into()),
        ("bwrap", platform::find("bwrap").is_some().into()),
        (
            "installCommand",
            command
                .as_ref()
                .map(|(p, a)| format!("{} {}", p.display(), a.join(" ")))
                .unwrap_or_default()
                .into(),
        ),
        ("canInstall", command.is_ok().into()),
    ])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dependency_commands_are_fixed_package_allowlists() {
        let (p, a) = flatpak_command("ubuntu").unwrap();
        assert_eq!(p, "apt-get");
        assert_eq!(a, ["install", "--yes", "flatpak"]);
        assert!(flatpak_command("unknown; bad").is_none());
    }
}
