use super::background::run_quietly;
use super::process::{self, RobloxProcess};
use super::process_tuning::{PriorityClass, ProcessTuning, is_crash};
use super::{cache, live_log, mods, player_log, power_plan, roblox, tuning};
use crate::state::{AppState, Client};
use gtk::glib;
use std::cell::Cell;
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const LOOK_FOR_ROBLOX_EVERY: Duration = Duration::from_secs(2);
const CHECK_RUNNING_ROBLOX_EVERY: Duration = Duration::from_secs(1);
const LOOK_FOR_INSTALLATIONS_EVERY: Duration = Duration::from_secs(10);
const PATIENCE_FOR_THE_FIRST_WINDOW: Duration = Duration::from_secs(60);
const CHECKS_BEFORE_A_HIDDEN_WINDOW_COUNTS_AS_CLOSED: u32 = 3;
const FRESHLY_STARTED: Duration = Duration::from_secs(60);
const FORCE_STOP_DELAY: Duration = Duration::from_secs(10);
const COUNT_PLAYTIME_EVERY: Duration = Duration::from_secs(60);
const PROPERTIES_THAT_DECIDE_PROCESS_TUNING: [&str; 4] = [
    "performance-boost",
    "process-priority",
    "save-power-in-background",
    "cpu-core-limit",
];

static WATCH: Mutex<Watch> = Mutex::new(Watch::new());

thread_local! {
    static COUNTED_UNTIL: Cell<Option<Instant>> = const { Cell::new(None) };
}

struct Watch {
    tuning: ProcessTuning,
    expected_since: [Option<Instant>; 2],
    process_ids: [Option<u32>; 2],
}

impl Watch {
    const fn new() -> Self {
        Self {
            tuning: ProcessTuning::UNTOUCHED,
            expected_since: [None; 2],
            process_ids: [None; 2],
        }
    }
}

fn watch() -> MutexGuard<'static, Watch> {
    WATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

enum Event {
    Opened(Client),
    LogFound(Client, File, Arc<AtomicBool>),
    Closed {
        client: Client,
        crashed: bool,
        has_exited: bool,
    },
    NeverOpened(Client),
    InstallationsChanged,
    TuningFailed(String),
}

type Events = async_channel::Sender<Event>;

pub fn initialize(state: &AppState) {
    state.follow_properties(&PROPERTIES_THAT_DECIDE_PROCESS_TUNING, |state| {
        watch().tuning = ProcessTuning {
            priority: state.process_priority(),
            saves_power_in_background: state.save_power_in_background(),
            core_limit: state.cpu_core_limit(),
            full_speed: state.performance_boost(),
        };
    });
    give_back_power_plan(state);

    let (events, received_events) = async_channel::unbounded();
    for client in Client::ALL {
        let events = events.clone();
        std::thread::spawn(move || Watcher::new(client, events).run());
    }
    glib::spawn_future_local(glib::clone!(
        #[strong]
        state,
        async move {
            while let Ok(event) = received_events.recv().await {
                handle(&state, event);
            }
        }
    ));
    glib::timeout_add_local(
        COUNT_PLAYTIME_EVERY,
        glib::clone!(
            #[strong]
            state,
            move || {
                count_playtime(&state);
                glib::ControlFlow::Continue
            }
        ),
    );
}

pub fn expect(state: &AppState, client: Client) {
    watch().expected_since[client as usize] = Some(Instant::now());
    state.set_client_graphics_started(client, false);
    state.set_client_running(client, true);
}

pub fn priority_at_start() -> PriorityClass {
    watch().tuning.priority_class(true)
}

pub fn leave(state: &AppState) {
    count_playtime(state);
    give_back_power_plan(state);
}

fn client_process(client: Client) -> Option<u32> {
    watch().process_ids[client as usize]
}

fn hold_fastest_power_plan(state: &AppState) {
    if state.fastest_power_plan()
        && let Err(error) = power_plan::hold_fastest()
    {
        state.append_log(&format!("The power plan stays as it was: {error:#}\n"));
    }
}

fn give_back_power_plan(state: &AppState) {
    if let Err(error) = power_plan::release() {
        state.append_log(&format!(
            "The power plan didn't go back to what it was: {error:#}\n"
        ));
    }
}

pub fn stop(state: &AppState, client: Client) {
    if !state.is_running(client) || state.is_stopping(client) {
        return;
    }
    let Some(process_id) = client_process(client) else {
        return;
    };
    state.set_client_stopping(client, true);
    process::ask_to_close(process_id);
    let state = state.clone();
    glib::timeout_add_local_once(FORCE_STOP_DELAY, move || {
        if client_process(client) != Some(process_id) {
            return;
        }
        if let Err(error) = process::end(process_id) {
            state.set_client_stopping(client, false);
            state.report_error(&format!("Roblox didn't close: {error}"));
        }
    });
}

fn handle(state: &AppState, event: Event) {
    match event {
        Event::Opened(client) => {
            state.set_client_running(client, true);
            state.set_client_graphics_started(client, true);
            if client == Client::Player {
                COUNTED_UNTIL.set(Some(Instant::now()));
            }
            process::make_room_for_roblox(true);
            hold_fastest_power_plan(state);
        }
        Event::LogFound(client, log, writer_finished) => {
            live_log::follow(state, client, log, writer_finished)
        }
        Event::Closed {
            client,
            crashed,
            has_exited,
        } => finish(
            state,
            client,
            crashed && !state.is_stopping(client),
            has_exited,
        ),
        Event::NeverOpened(client) => {
            stop_showing_as_running(state, client);
            state.report_error(&format!(
                "{} didn't open. Start it once from the Windows Start menu to see what it says.",
                client.name()
            ));
        }
        Event::InstallationsChanged => {
            super::refresh(state);
            tuning::apply_quietly(state);
        }
        Event::TuningFailed(problem) => {
            state.append_log(&format!(
                "Roblox keeps the speed Windows gave it: {problem}\n"
            ));
        }
    }
}

fn finish(state: &AppState, client: Client, crashed: bool, has_exited: bool) {
    count_playtime(state);
    if !Client::ALL
        .into_iter()
        .any(|other| other != client && state.is_running(other))
    {
        give_back_power_plan(state);
        process::make_room_for_roblox(false);
    }
    if client == Client::Player {
        COUNTED_UNTIL.set(None);
        let set_aside = mods::finish_session(crashed);
        if !set_aside.is_empty() {
            state.report_error(&format!(
                "Roblox crashed right after you added mods, so these are switched off for now: {}. Settings lets you switch them back on.",
                set_aside.join(", ")
            ));
        }
        if has_exited && state.clear_traces_after_playing() {
            clear_traces(state);
        }
    }
    stop_showing_as_running(state, client);
    super::refresh(state);
    tuning::apply_quietly(state);
}

fn stop_showing_as_running(state: &AppState, client: Client) {
    state.set_client_stopping(client, false);
    state.set_client_running(client, false);
    state.set_client_graphics_started(client, false);
}

fn clear_traces(state: &AppState) {
    let state = state.clone();
    run_quietly(cache::remove_traces, move |removed| {
        if let Err(error) = removed {
            state.report_error(&format!(
                "Some of Roblox's files are still there: {error:#}"
            ));
        }
    });
}

fn count_playtime(state: &AppState) {
    let Some(counted_until) = COUNTED_UNTIL.get() else {
        return;
    };
    let seconds = counted_until.elapsed().as_secs();
    COUNTED_UNTIL.set(Some(counted_until + Duration::from_secs(seconds)));
    state.set_playtime_seconds(state.playtime_seconds() + seconds);
}

struct Watcher {
    client: Client,
    events: Events,
    installations: [Option<PathBuf>; 2],
    looked_for_installations_at: Instant,
    log_in_background: Option<(PathBuf, u64)>,
}

impl Watcher {
    fn new(client: Client, events: Events) -> Self {
        Self {
            client,
            events,
            installations: Client::ALL.map(roblox::executable),
            looked_for_installations_at: Instant::now(),
            log_in_background: None,
        }
    }

    fn run(mut self) {
        loop {
            match self.open_process() {
                Some(process_id) => self.follow(process_id),
                None => {
                    self.give_up_on_a_client_that_never_opened();
                    if self.client == Client::Player {
                        self.look_for_installations();
                    }
                    std::thread::sleep(LOOK_FOR_ROBLOX_EVERY);
                }
            }
            if self.events.is_closed() {
                return;
            }
        }
    }

    fn send(&self, event: Event) {
        let _ = self.events.send_blocking(event);
    }

    fn open_process(&mut self) -> Option<u32> {
        let running = process::running_clients().ok()?;
        running
            .into_iter()
            .filter(|running| running.client == self.client)
            .find(|running| {
                let is_open = process::has_visible_window(running.process_id);
                if !is_open && self.client == Client::Player {
                    self.log_in_background = newest_log(running.process_id, Client::Player)
                        .and_then(|log| Some((log.clone(), log.metadata().ok()?.len())));
                }
                is_open
            })
            .map(|running| running.process_id)
    }

    fn give_up_on_a_client_that_never_opened(&self) {
        let mut watch = watch();
        let Some(expected_since) = &mut watch.expected_since[self.client as usize] else {
            return;
        };
        if process::installer_is_running() {
            *expected_since = Instant::now();
        } else if expected_since.elapsed() > PATIENCE_FOR_THE_FIRST_WINDOW {
            watch.expected_since[self.client as usize] = None;
            drop(watch);
            self.send(Event::NeverOpened(self.client));
        }
    }

    fn look_for_installations(&mut self) {
        if self.looked_for_installations_at.elapsed() < LOOK_FOR_INSTALLATIONS_EVERY {
            return;
        }
        self.looked_for_installations_at = Instant::now();
        let installations = Client::ALL.map(roblox::executable);
        if installations != self.installations {
            self.installations = installations;
            self.send(Event::InstallationsChanged);
        }
    }

    fn follow(&mut self, process_id: u32) {
        let client = self.client;
        let Some(mut process) = RobloxProcess::open(process_id) else {
            std::thread::sleep(LOOK_FOR_ROBLOX_EVERY);
            return;
        };
        {
            let mut watch = watch();
            watch.expected_since[client as usize] = None;
            watch.process_ids[client as usize] = Some(process_id);
        }
        self.send(Event::Opened(client));

        let log_finished = Arc::new(AtomicBool::new(false));
        let mut log_is_followed = false;
        let mut reported_tuning_problem = false;
        let mut hidden_checks = 0;
        let exit_code = loop {
            if !log_is_followed && let Some(log) = self.open_log(&process, client) {
                self.send(Event::LogFound(client, log, log_finished.clone()));
                log_is_followed = true;
            }
            if client == Client::Player {
                let wanted = watch().tuning;
                if let Err(error) = process.tune(wanted)
                    && !reported_tuning_problem
                {
                    reported_tuning_problem = true;
                    self.send(Event::TuningFailed(error.to_string()));
                }
            }
            if let Some(exit_code) = process.wait_for_exit(CHECK_RUNNING_ROBLOX_EVERY) {
                break Some(exit_code);
            }
            hidden_checks = if process::has_visible_window(process_id) {
                0
            } else {
                hidden_checks + 1
            };
            if hidden_checks >= CHECKS_BEFORE_A_HIDDEN_WINDOW_COUNTS_AS_CLOSED {
                break None;
            }
        };

        log_finished.store(true, Ordering::Release);
        self.log_in_background = None;
        watch().process_ids[client as usize] = None;
        self.send(Event::Closed {
            client,
            crashed: exit_code.is_some_and(is_crash),
            has_exited: exit_code.is_some(),
        });
    }

    fn open_log(&self, process: &RobloxProcess, client: Client) -> Option<File> {
        let logs = cache::logs_directory()?;
        let path = player_log::newest_since(&logs, client, process.started_at())?;
        let mut log = File::open(&path).ok()?;
        let was_running_before = process
            .started_at()
            .elapsed()
            .is_ok_and(|age| age > FRESHLY_STARTED);
        let start = match &self.log_in_background {
            Some((seen, length)) if *seen == path => SeekFrom::Start(*length),
            _ if was_running_before => SeekFrom::End(0),
            _ => SeekFrom::Start(0),
        };
        log.seek(start).ok()?;
        Some(log)
    }
}

fn newest_log(process_id: u32, client: Client) -> Option<PathBuf> {
    let process = RobloxProcess::open(process_id)?;
    player_log::newest_since(&cache::logs_directory()?, client, process.started_at())
}
