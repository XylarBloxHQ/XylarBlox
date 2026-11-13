//! Publisher-signature checks with the operating system's own verifier.
//! Activation is blocked unless Roblox Corporation's signature is valid.
use crate::Result;
#[cfg(any(windows, target_os = "macos"))]
use std::{
    path::Path,
    process::{Command, Stdio},
};

#[cfg(windows)]
pub fn windows_player(exe: &Path) -> Result<()> {
    // The path travels in an environment variable, never in the script text.
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:XYLAR_VERIFY_PATH; \
                  Write-Output $s.Status; Write-Output $s.SignerCertificate.Subject";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("XYLAR_VERIFY_PATH", exe)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run Windows signature verification: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines().map(str::trim);
    let status = lines.next().unwrap_or("");
    let subject = lines.next().unwrap_or("");
    windows_result(out.status.success(), status, subject)
}
pub fn windows_result(ran: bool, status: &str, subject: &str) -> Result<()> {
    if !ran || status != "Valid" {
        return Err(format!(
            "Windows did not report a valid Authenticode signature for Roblox ({status}). The download was not activated."
        ));
    }
    if !subject
        .split(',')
        .any(|part| part.trim() == "O=Roblox Corporation" || part.trim() == "CN=Roblox Corporation")
    {
        return Err("Roblox's executable is signed by an unexpected publisher. The download was not activated.".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn mac_bundle(app: &Path) -> Result<()> {
    let verify = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run codesign: {e}"))?;
    let details = Command::new("/usr/bin/codesign")
        .args(["--display", "--verbose=2"])
        .arg(app)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run codesign: {e}"))?;
    mac_result(
        verify.status.success(),
        &String::from_utf8_lossy(&details.stderr),
    )
}
pub fn mac_result(valid: bool, details: &str) -> Result<()> {
    if !valid {
        return Err("macOS reported an invalid code signature for the Roblox download. It was not activated.".into());
    }
    let identifier = details
        .lines()
        .any(|l| l.trim() == "Identifier=com.roblox.RobloxPlayer");
    let authority = details.lines().any(|l| {
        l.trim()
            .strip_prefix("Authority=Developer ID Application: Roblox Corporation")
            .is_some()
    });
    if !identifier || !authority {
        return Err("The Roblox download is not signed as com.roblox.RobloxPlayer by Roblox Corporation. It was not activated.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_policy_requires_valid_roblox_publisher() {
        let subject =
            "CN=Roblox Corporation, O=Roblox Corporation, L=San Mateo, S=California, C=US";
        assert!(windows_result(true, "Valid", subject).is_ok());
        assert!(windows_result(true, "HashMismatch", subject).is_err());
        assert!(windows_result(false, "Valid", subject).is_err());
        assert!(windows_result(true, "Valid", "CN=Roblox Corporation Fake Ltd").is_err());
        let details = "Executable=/x\nIdentifier=com.roblox.RobloxPlayer\nAuthority=Developer ID Application: Roblox Corporation (TEAMID)\nAuthority=Developer ID Certification Authority\n";
        assert!(mac_result(true, details).is_ok());
        assert!(mac_result(false, details).is_err());
        assert!(
            mac_result(
                true,
                &details.replace("com.roblox.RobloxPlayer", "com.evil")
            )
            .is_err()
        );
        assert!(mac_result(true, &details.replace("Roblox Corporation", "Someone")).is_err());
    }
}
