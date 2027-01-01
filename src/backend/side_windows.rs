use super::after_playing::Cleanup;
use super::background::run_task;
use super::launch::{self, FORCE_STOP_DELAY};
use super::runners::Runner;
use super::session_vault::OpenSession;
use super::web_window::{RunningWebWindow, WebWindow};
use super::{
    accounts, android, core_dumps, cpu_limit, prefix, privacy_limits, release_channel,
    roblox_settings, selected_runner, session_vault, vpn_guard, yx,
};
use crate::localization::{tr, tr_format};
use crate::state::{AppState, Client, Runtime};
use anyhow::Context;
use gtk::{gio, glib};
use nix::sys::signal::Signal;
use std::cell::RefCell;
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const LOG_FILE: &str = "roblox.log";
const CHECK_EVERY: Duration = Duration::from_millis(300);
const SHORTEST_NORMAL_SESSION: Duration = Duration::from_secs(20);

struct SideWindow {
    account: String,
    process_group: i32,
    asked_to_close: bool,
}

#[derive(Default)]
struct Resources {
    session: Option<OpenSession>,
    web: Option<RunningWebWindow>,
    overlay: Option<tempfile::TempDir>,
    rosemary_prefix: Option<PathBuf>,
}

thread_local! {
    static OPEN: RefCell<Vec<SideWindow>> = const { RefCell::new(Vec::new()) };
}

pub fn can_open(state: &AppState) -> bool {
    state.runtime() == Runtime::Rosemary
        && state.is_running(Client::Player)
        && !state.is_stopping(Client::Player)
    state.is_running(Client::Player)
        && (launch::has_primary_process() || !state.accounts_playing_beside().is_empty())
        && !state.stopping()
        && !state.busy()
        && (state.runtime() != Runtime::Rosemary
            || prefix::directory_for(&state.prefix()).is_some())
}

pub fn open(state: &AppState, account: &str) {
    if !can_open(state)
        || account == accounts::current(state)
        || !accounts::names(state).iter().any(|name| name == account)
        || state
            .accounts_playing_beside()
            .iter()
            .any(|open| open == account)
    {
        return;
    }
    if state.runtime() != Runtime::Rosemary {
        open_with_own_profile(state, account);
        return;
    }
    let Some(prefix_directory) = accounts::directory_beside(state, account) else {
        return;
    };
    let Some(runner) = selected_runner(state).filter(Runner::is_installed) else {
        state.report_error(tr(
            "Your runner is missing. Pick a different one in Settings.",
        ));
        return;
    };

    let account = account.to_owned();
    let rosemary = runner.executable.clone();
    let prepared = prefix_directory.clone();
    run_task(
        state,
        move |progress| {
            if prefix::has_darwin_base(&prepared) {
                prefix::update_darwin_base_if_outdated(&rosemary, &prepared, progress)
            } else {
                progress.step(tr("Preparing the other account"));
                prefix::install_darwin_base(&rosemary, &prepared)
            }
        },
        move |state, ()| {
            if let Err(error) = start(state, &runner, &account, &prefix_directory) {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

fn start(
    state: &AppState,
    runner: &Runner,
    account: &str,
    prefix_directory: &Path,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        state.is_running(Client::Player) && !state.is_stopping(Client::Player),
        tr("Roblox was closed in the meantime, so the other account wasn't opened.")
    );
    vpn_guard::ensure_connected(state)?;
    privacy_limits::ensure_enforceable(state, Client::Player, &runner.executable)?;
    roblox_settings::start_from_the_same(state, prefix_directory)?;
    release_channel::keep_player_on_production(prefix_directory);

    let mut command = launch::command_beside(state, runner, prefix_directory)?;
    let mut log = File::create(prefix_directory.join(LOG_FILE))?;
    let open_session = session_vault::open_in(state, prefix_directory).context(tr(
        "The other account's sign-in couldn't be unlocked. Unlock your keyring and try again.",
    ))?;
    let web_window = state
        .web_window()
        .then(|| WebWindow::for_prefix(Some(prefix_directory), state.encrypt_session()))
        .flatten()
        .and_then(|web_window| launch::start_web_window(web_window, &mut command, &mut log));
    spawn(
        state,
        account,
        command,
        log,
        Resources {
            session: open_session,
            web: web_window,
            rosemary_prefix: Some(prefix_directory.to_owned()),
            ..Resources::default()
        },
    )
}

fn open_with_own_profile(state: &AppState, account: &str) {
    let runtime = state.runtime();
    let account = account.to_owned();
    run_task(
        state,
        move |progress| {
            progress.ensure_not_cancelled()?;
            Ok(if runtime == Runtime::Android {
                android::web_helper_words()
            } else {
                Vec::new()
            })
        },
        move |state, helpers| {
            let result = (|| {
                anyhow::ensure!(
                    state.runtime() == runtime,
                    tr("The runtime changed before Roblox could open.")
                );
                anyhow::ensure!(
                    state.is_running(Client::Player)
                        && !state.stopping()
                        && (launch::has_primary_process()
                            || !state.accounts_playing_beside().is_empty()),
                    tr("Roblox was closed in the meantime, so the other account wasn't opened.")
                );
                vpn_guard::ensure_connected(state)?;
                let (command, directory, overlay) = if runtime == Runtime::Android {
                    let (command, overlay) = android::command_for(state, &account, &helpers, None)?;
                    (command, android::profile_directory(&account), overlay)
                } else {
                    (
                        yx::command_beside(state, &account)?,
                        yx::profile_root(&account),
                        None,
                    )
                };
                let log = File::create(directory.join(LOG_FILE))?;
                let session = if runtime == Runtime::Android {
                    session_vault::open_android_profile(state, &account)?
                } else {
                    None
                };
                spawn(
                    state,
                    &account,
                    command,
                    log,
                    Resources {
                        session,
                        overlay,
                        ..Resources::default()
                    },
                )
            })();
            if let Err(error) = result {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

fn spawn(
    state: &AppState,
    account: &str,
    mut command: Command,
    log: File,
    resources: Resources,
) -> anyhow::Result<()> {
    let Resources {
        session,
        web,
        overlay,
        rosemary_prefix,
    } = resources;
    let runtime = state.runtime();
    let spawned = log.try_clone().and_then(|output| {
        command
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(log)
            .process_group(0);
        cpu_limit::limit(&mut command, state.cpu_core_limit());
        if state.forbid_core_dumps() {
            core_dumps::forbid(&mut command);
        }
        launch::end_when_xylarblox_ends(&mut command);
        command.spawn()
    });
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            if let Some(open_session) = session {
                open_session.close(true)?;
            }
            return Err(error).context(tr("The second Roblox window couldn't start."));
        }
    };

    let process_group = child.id() as i32;
    OPEN.with_borrow_mut(|open| {
        open.push(SideWindow {
            account: account.to_owned(),
            process_group,
            asked_to_close: false,
        });
    });
    show_open(state);

    let (exit_sender, exit_receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let exited_cleanly = child.wait().is_ok_and(|status| status.success());
        drop(web);
        drop(overlay);
        let _ = exit_sender.send_blocking(exited_cleanly);
    });
    let state = state.clone();
    let account = account.to_owned();
    let started_at = Instant::now();
    glib::spawn_future_local(async move {
        let exited_cleanly = exit_receiver.recv().await.unwrap_or(true);
        let closed_right_away = started_at.elapsed() < SHORTEST_NORMAL_SESSION;
        let cleanup = match runtime {
            Runtime::Rosemary => rosemary_prefix.and_then(|path| Cleanup::wanted_in(&state, path)),
            Runtime::Android => Cleanup::wanted_for_android_account(&state, &account, false),
            Runtime::Yx => None,
        };
        finish(&state, cleanup, session).await;
        let was_asked_to_close = forget(process_group);
        show_open(&state);
        if !exited_cleanly && closed_right_away && !was_asked_to_close {
            state.report_error(&tr_format!(
                "The window playing as {account} closed by itself.",
                account = account
            ));
        }
    });
    Ok(())
}

async fn finish(state: &AppState, cleanup: Option<Cleanup>, open_session: Option<OpenSession>) {
    if let Some(cleanup) = cleanup {
        let failures = gio::spawn_blocking(move || cleanup.run())
            .await
            .unwrap_or_default();
        if !failures.is_empty() {
            state.report_error(&failures.join("\n"));
        }
    }
    launch::lock_session(state, open_session).await;
}

pub fn close(account: &str) {
    close_those(|window| window.account == account);
}

pub fn close_all() {
    close_those(|_| true);
}

pub async fn wait_until_closed(state: &AppState) {
    while !state.accounts_playing_beside().is_empty() {
        glib::timeout_future(CHECK_EVERY).await;
    }
}

fn close_those(is_wanted: impl Fn(&SideWindow) -> bool) {
    let process_groups: Vec<i32> = OPEN.with_borrow_mut(|open| {
        open.iter_mut()
            .filter(|window| is_wanted(window))
            .map(|window| {
                window.asked_to_close = true;
                window.process_group
            })
            .collect()
    });
    for process_group in process_groups {
        launch::signal_process_group(process_group, Signal::SIGTERM);
        glib::timeout_add_local_once(FORCE_STOP_DELAY, move || {
            if is_open(process_group) {
                launch::signal_process_group(process_group, Signal::SIGKILL);
            }
        });
    }
}

fn is_open(process_group: i32) -> bool {
    OPEN.with_borrow(|open| {
        open.iter()
            .any(|window| window.process_group == process_group)
    })
}

fn forget(process_group: i32) -> bool {
    OPEN.with_borrow_mut(|open| {
        let position = open
            .iter()
            .position(|window| window.process_group == process_group);
        position.is_some_and(|position| open.remove(position).asked_to_close)
    })
}

fn show_open(state: &AppState) {
    state.set_accounts_playing_beside(OPEN.with_borrow(|open| {
        open.iter()
            .map(|window| window.account.clone())
            .collect::<Vec<_>>()
    }));
}

#[test]
fn closing_one_extra_window_keeps_the_other_running() {
    let state: AppState = glib::Object::new();
    state.set_runtime(Runtime::Yx);
    for profile in ["First", "Second"] {
        let mut command = Command::new("/bin/sleep");
        command.arg("15");
        spawn(
            &state,
            profile,
            command,
            tempfile::tempfile().unwrap(),
            Resources::default(),
        )
        .unwrap();
    }
    let wait = |expected: &[&str]| {
        let context = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(3);
        while state.accounts_playing_beside() != expected && Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(state.accounts_playing_beside(), expected);
    };
    close("First");
    wait(&["Second"]);
    close_all();
    wait(&[]);
}
