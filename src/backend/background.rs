use crate::state::AppState;
use anyhow::{anyhow, ensure};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const TASK_STOPPED_UNEXPECTEDLY: &str = "A background job ended before it was done.";

thread_local! {
    static RUNNING_TASK_IS_CANCELLED: RefCell<Arc<AtomicBool>> = RefCell::default();
}

#[derive(Debug)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("Cancelled")
    }
}

impl std::error::Error for Cancelled {}

enum ProgressUpdate {
    Step(String),
    Fraction(f64),
    CanBeCancelled(bool),
}

pub struct Progress {
    updates: async_channel::Sender<ProgressUpdate>,
    last_reported_percent: Cell<Option<u32>>,
    is_cancelled: Arc<AtomicBool>,
}

impl Progress {
    pub fn ensure_not_cancelled(&self) -> anyhow::Result<()> {
        ensure!(!self.is_cancelled.load(Ordering::Acquire), Cancelled);
        Ok(())
    }

    pub fn while_cancellable<T>(
        &self,
        work: impl FnOnce() -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        let report = |can_be_cancelled| {
            let _ = self
                .updates
                .send_blocking(ProgressUpdate::CanBeCancelled(can_be_cancelled));
        };
        report(true);
        let result = work();
        report(false);
        result
    }

    pub fn step(&self, description: impl Into<String>) {
        self.last_reported_percent.set(None);
        let _ = self
            .updates
            .send_blocking(ProgressUpdate::Step(description.into()));
    }

    pub fn fraction(&self, fraction: f64) {
        let percent = (fraction * 100.0) as u32;
        if self.last_reported_percent.replace(Some(percent)) != Some(percent) {
            let _ = self
                .updates
                .send_blocking(ProgressUpdate::Fraction(fraction));
        }
    }
}

pub fn cancel_task(state: &AppState) {
    if state.task_can_be_cancelled() {
        state.set_task_can_be_cancelled(false);
        RUNNING_TASK_IS_CANCELLED
            .with_borrow(|is_cancelled| is_cancelled.store(true, Ordering::Release));
    }
}

pub fn run_task<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(&Progress) -> anyhow::Result<T> + Send + 'static,
    when_finished: impl FnOnce(&AppState, T) + 'static,
) {
    let (update_sender, update_receiver) = async_channel::unbounded();
    let (result_sender, result_receiver) = async_channel::bounded(1);
    let is_cancelled = Arc::new(AtomicBool::new(false));
    RUNNING_TASK_IS_CANCELLED.replace(is_cancelled.clone());

    std::thread::spawn(move || {
        let progress = Progress {
            updates: update_sender,
            last_reported_percent: Cell::new(None),
            is_cancelled,
        };
        let result = work(&progress);
        let _ = result_sender.send_blocking(result);
    });

    state.set_busy(true);
    let state = state.clone();
    glib::spawn_future_local(async move {
        while let Ok(update) = update_receiver.recv().await {
            match update {
                ProgressUpdate::Step(description) => {
                    state.set_task_description(description);
                    state.set_task_progress(0.0);
                }
                ProgressUpdate::Fraction(fraction) => state.set_task_progress(fraction),
                ProgressUpdate::CanBeCancelled(can_be_cancelled) => {
                    state.set_task_can_be_cancelled(can_be_cancelled)
                }
            }
        }

        let result = result_receiver
            .recv()
            .await
            .unwrap_or_else(|_| Err(anyhow!(TASK_STOPPED_UNEXPECTEDLY)));

        state.set_task_description("");
        state.set_task_progress(0.0);
        state.set_task_can_be_cancelled(false);

        match result {
            Ok(value) => when_finished(&state, value),
            Err(error) if error.is::<Cancelled>() => super::refresh(&state),
            Err(error) => state.report_error(&format!("{error:#}")),
        }

        state.set_busy(false);
    });
}

pub fn run_quietly<T: Send + 'static>(
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
    when_finished: impl FnOnce(anyhow::Result<T>) + 'static,
) {
    let (result_sender, result_receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = result_sender.send_blocking(work());
    });

    glib::spawn_future_local(async move {
        let result = result_receiver
            .recv()
            .await
            .unwrap_or_else(|_| Err(anyhow!(TASK_STOPPED_UNEXPECTEDLY)));
        when_finished(result);
    });
}
