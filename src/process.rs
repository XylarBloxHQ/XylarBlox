use crate::state::Client;

#[cfg(windows)]
pub fn tasklist(filter: &str) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const WITHOUT_CONSOLE_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("tasklist.exe")
        .args(["/FI", filter, "/FO", "CSV", "/NH"])
        .creation_flags(WITHOUT_CONSOLE_WINDOW)
        .output()
}

pub fn client_in_tasklist(csv: &str) -> Option<Client> {
    csv.lines().find_map(|line| {
        let image = line.split(',').next()?.trim().trim_matches('"');
        if image.eq_ignore_ascii_case("RobloxPlayerBeta.exe") {
            Some(Client::Player)
        } else if image.eq_ignore_ascii_case("RobloxStudioBeta.exe") {
            Some(Client::Studio)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_the_image_column_and_exact_process_name() {
        assert_eq!(
            client_in_tasklist("\"RobloxPlayerBeta.exe\",\"123\""),
            Some(Client::Player)
        );
        assert_eq!(
            client_in_tasklist("\"robloxstudiobeta.EXE\",\"999\""),
            Some(Client::Studio)
        );
        assert_eq!(
            client_in_tasklist("\"FakeRobloxPlayerBeta.exe\",\"1\""),
            None
        );
        assert_eq!(
            client_in_tasklist("\"example.exe\",\"RobloxPlayerBeta.exe\""),
            None
        );
        assert_eq!(client_in_tasklist(""), None);
    }
}
