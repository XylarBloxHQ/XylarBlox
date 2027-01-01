use super::core_pinning::processes_in;
use crate::localization::tr;
use crate::state::{AppState, Client};
use gtk::glib;
use std::fs;
use std::time::Duration;

const CHECK_EVERY: Duration = Duration::from_secs(2);
const KIB_PER_MIB: u64 = 1024;
const OCCUPIED_BY_A_PROCESS: [&str; 3] = ["RssAnon:", "RssShmem:", "VmSwap:"];

pub fn close_roblox_above_the_limit(state: &AppState, client: Client, process_group: i32) {
    let state = state.clone();
    glib::timeout_add_local(CHECK_EVERY, move || {
        if !state.is_running(client) || state.is_stopping(client) {
            return glib::ControlFlow::Break;
        }
        if is_over(state.memory_limit_mb(), process_group) {
            super::stop(&state, client);
            state.report_error(tr(
                "Roblox went over your memory limit, so XylarBlox closed it.",
            ));
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn is_over(limit_mib: u32, process_group: i32) -> bool {
    limit_mib > 0 && used_mib(process_group) > u64::from(limit_mib)
}

fn used_mib(process_group: i32) -> u64 {
    processes_in(process_group)
        .filter_map(|process| fs::read_to_string(format!("/proc/{process}/status")).ok())
        .map(|status| occupied_kib(&status))
        .sum::<u64>()
        / KIB_PER_MIB
}

fn occupied_kib(status: &str) -> u64 {
    status
        .lines()
        .filter_map(|line| {
            let (_, size) = OCCUPIED_BY_A_PROCESS
                .iter()
                .find_map(|field| line.split_once(field))?;
            size.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{is_over, occupied_kib, used_mib};
    use std::io::{BufRead, BufReader};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    #[test]
    fn memory_in_swap_counts_and_files_on_disk_do_not() {
        let status = "VmRSS:\t  900 kB\nRssAnon:\t  100 kB\nRssFile:\t  780 kB\nRssShmem:\t   20 kB\nVmSwap:\t    5 kB\n";
        assert_eq!(occupied_kib(status), 125);
        assert_eq!(occupied_kib("Name:\tkthreadd\n"), 0);
    }

    #[test]
    fn only_a_limit_that_is_passed_closes_roblox() {
        let these_tests = nix::unistd::getpgrp().as_raw();
        assert!(is_over(1, these_tests));
        assert!(!is_over(0, these_tests));
        assert!(!is_over(u32::MAX, these_tests));
    }

    #[test]
    fn the_whole_process_group_is_counted() {
        let mut shell = Command::new("bash")
            .args([
                "-c",
                "filled=$(head -c 60000000 /dev/zero | tr '\\0' x); echo ready; read",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut answer = String::new();
        BufReader::new(shell.stdout.take().unwrap())
            .read_line(&mut answer)
            .unwrap();
        let used = used_mib(shell.id() as i32);
        shell.kill().unwrap();
        shell.wait().unwrap();
        assert!((50..400).contains(&used), "{used}");
    }
}
