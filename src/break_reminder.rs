//! "Break after 90 minutes": after a long stretch at the PC without a pause, a card in the
//! corner offers a 10-minute break. Nothing happens unless it's accepted; "Later" asks again
//! a quarter of an hour later. Stepping away for a few minutes counts as a pause.
//!
//! Never during an active (unpaused) Pomodoro, which has breaks of its own. The break locks this PC only.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use slint::{Timer, TimerMode};

use crate::reminder::Reminder;
use crate::session::SessionKind;
use crate::{App, i18n, power};

/// How often to look whether the PC is being used
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// How long at the PC before a break is offered
pub const AT_THE_PC_FOR: Duration = Duration::from_secs(90 * 60);
/// This long without touching the mouse or keyboard counts as a pause
const PAUSE: Duration = Duration::from_secs(5 * 60);
/// A longer gap between two checks means the PC was asleep: a pause too
const SLEPT: Duration = Duration::from_secs(60);
pub const BREAK: Duration = Duration::from_secs(10 * 60);
/// "Later" asks again after this
const LATER: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct State {
    // Wall-clock time, so a PC that slept in between doesn't count as used
    last_check: Cell<Option<SystemTime>>,
    at_the_pc_since: Cell<Option<SystemTime>>,
    not_before: Cell<Option<SystemTime>>,
    card: RefCell<Option<Reminder>>,
}

impl State {
    pub fn card_shown(&self) -> bool {
        self.card.borrow().is_some()
    }

    /// Makes room for another card. The time at the PC still counts.
    pub fn hide_card(&self) {
        let card = self.card.take();
        drop(card);
    }

    /// Back to zero, as after a pause
    fn reset(&self) {
        self.at_the_pc_since.set(None);
        self.not_before.set(None);
        // Taken out first: dropping the card must not happen inside the borrow
        let card = self.card.take();
        drop(card);
    }

    /// Pure step of the 90-minute tracker: updates timers and returns how long the PC has been
    /// used when a break should be offered now.
    fn evaluate(
        &self,
        now: SystemTime,
        enabled: bool,
        idle: Duration,
        unlocked: bool,
        busy: bool,
        card_shown: bool,
    ) -> Option<Duration> {
        let since_last_check = self.last_check.replace(Some(now)).and_then(|last| now.duration_since(last).ok());
        let pause = since_last_check.is_none_or(|gap| gap > SLEPT) || idle >= PAUSE || !unlocked || busy;
        if pause || !enabled {
            if self.at_the_pc_since.get().is_some() {
                self.reset();
            }
            return None;
        }
        let since = self.at_the_pc_since.get().unwrap_or(now);
        self.at_the_pc_since.set(Some(since));
        let used = now.duration_since(since).unwrap_or_default();
        let later = self.not_before.get().is_some_and(|not_before| now < not_before);
        if used < AT_THE_PC_FOR || later || card_shown {
            return None;
        }
        Some(used)
    }

    /// Snoozes the offer for `LATER` minutes from `now`
    fn snooze(&self, now: SystemTime) {
        self.not_before.set(Some(now + LATER));
    }
}

/// Starts watching how long the PC is used. The checks stop when the timer is dropped.
pub fn start_checking() -> Timer {
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, CHECK_EVERY, || crate::with_app(check));
    timer
}

/// "Break after 90 minutes", in the Schedule tab
pub fn toggle(app: &Rc<App>) {
    let mut settings = app.settings.borrow_mut();
    settings.break_reminder = !settings.break_reminder;
    settings.save();
    let on = settings.break_reminder;
    drop(settings);
    log!("[break-reminder] turned {}", if on { "on" } else { "off" });
    app.window.set_break_reminder(on);
    app.break_reminder.reset();
}

fn is_busy(in_session: bool, pomodoro: Option<&crate::pomodoro::Tracker>) -> bool {
    in_session || pomodoro.is_some_and(|t| t.paused_at().is_none())
}

fn check(app: &Rc<App>) {
    let busy = is_busy(app.session.borrow().is_some(), app.pomodoro.borrow().as_ref().map(|r| &r.tracker));
    let used = app.break_reminder.evaluate(
        SystemTime::now(),
        app.settings.borrow().break_reminder,
        power::idle_time(),
        power::desktop_unlocked(),
        busy,
        crate::card_shown(app),
    );
    if let Some(used) = used {
        offer(app, used);
    }
}

fn offer(app: &Rc<App>, used: Duration) {
    log!("[break-reminder] at the PC for {} min, offering a break", used.as_secs() / 60);
    // The buttons act on the next loop iteration: the card is closed from inside its own callback
    let heading = if i18n::is_italian() {
        format!("{} al PC", hours_and_minutes(used))
    } else {
        format!("{} at the PC", hours_and_minutes(used))
    };
    let minutes = BREAK.as_secs() / 60;
    let message = if i18n::is_italian() {
        format!("È ora di una pausa di {minutes} minuti?")
    } else {
        format!("Time for a {minutes}-minute break?")
    };
    let card = Reminder::ask(
        crate::reminder::Tone::Detox,
        &heading,
        &format!("{minutes} min"),
        &message,
        (i18n::pick("Take a break", "Fai una pausa"), || Timer::single_shot(Duration::ZERO, || crate::with_app(take_break))),
        (i18n::pick("Later", "Più tardi"), || Timer::single_shot(Duration::ZERO, || crate::with_app(later))),
    );
    match card {
        Ok(card) => *app.break_reminder.card.borrow_mut() = Some(card),
        Err(e) => log!("[break-reminder] couldn't show the card: {e}"),
    }
}

/// "1 h 30 min", "2 h"
fn hours_and_minutes(time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn take_break(app: &Rc<App>) {
    let state = &app.break_reminder;
    let busy = is_busy(app.session.borrow().is_some(), app.pomodoro.borrow().as_ref().map(|r| &r.tracker));
    if state.card.take().is_none() || busy {
        return;
    }
    log!("[break-reminder] break");
    state.reset();
    crate::start_lock(app, BREAK, SessionKind::Break);
}

fn later(app: &Rc<App>) {
    let state = &app.break_reminder;
    if state.card.take().is_some() {
        log!("[break-reminder] later");
        state.snooze(SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn min(m: u64) -> Duration {
        Duration::from_secs(m * 60)
    }

    /// Simulates regular 10-second ticks from `start` for `elapsed`, returning the last decision
    fn tick_for(state: &State, start: SystemTime, elapsed: Duration) -> Option<Duration> {
        let mut t = start;
        let end = start + elapsed;
        let mut offered = None;
        while t <= end {
            offered = state.evaluate(t, true, Duration::ZERO, true, false, false);
            t += CHECK_EVERY;
        }
        offered
    }

    #[test]
    fn time_at_the_pc_reads_naturally() {
        assert_eq!(hours_and_minutes(Duration::from_secs(45 * 60)), "45 min");
        assert_eq!(hours_and_minutes(Duration::from_secs(90 * 60 + 59)), "1 h 30 min");
        assert_eq!(hours_and_minutes(Duration::from_secs(120 * 60)), "2 h");
    }

    #[test]
    fn offers_break_after_90_minutes_and_snoozes_on_later() {
        let state = State::default();
        let t0 = SystemTime::UNIX_EPOCH + min(1000);
        // First tick establishes `last_check`; second tick starts counting
        assert_eq!(state.evaluate(t0, true, Duration::ZERO, true, false, false), None);
        let t1 = t0 + CHECK_EVERY;
        assert_eq!(tick_for(&state, t1, min(89)), None);
        // At 90 min of continuous use, the break is offered
        let t90 = t1 + AT_THE_PC_FOR;
        assert_eq!(state.evaluate(t90, true, Duration::ZERO, true, false, false), Some(AT_THE_PC_FOR));
        // "Later" snoozes for 15 minutes
        state.snooze(t90);
        assert_eq!(tick_for(&state, t90 + CHECK_EVERY, min(14)), None);
        let t105 = t90 + LATER;
        assert_eq!(state.evaluate(t105, true, Duration::ZERO, true, false, false), Some(AT_THE_PC_FOR + LATER));
    }

    #[test]
    fn sleep_idle_or_pomodoro_resets_the_counter() {
        let state = State::default();
        let t0 = SystemTime::UNIX_EPOCH + min(1000);
        state.evaluate(t0, true, Duration::ZERO, true, false, false);
        let t1 = t0 + CHECK_EVERY;
        assert_eq!(tick_for(&state, t1, min(60)), None);
        // A 5-minute idle gap resets the timer
        let t_idle = t1 + min(60) + CHECK_EVERY;
        assert_eq!(state.evaluate(t_idle, true, PAUSE, true, false, false), None);
        assert_eq!(state.at_the_pc_since.get(), None);

        // Build up 60 min again, then simulate sleep (2-minute jump between checks)
        let t2 = t_idle + CHECK_EVERY;
        assert_eq!(tick_for(&state, t2, min(60)), None);
        let after_sleep = t2 + min(60) + min(2);
        assert_eq!(state.evaluate(after_sleep, true, Duration::ZERO, true, false, false), None);
        assert_eq!(state.at_the_pc_since.get(), None);

        // Build up 60 min again, then start a Pomodoro (`busy = true`)
        let t3 = after_sleep + CHECK_EVERY;
        assert_eq!(tick_for(&state, t3, min(60)), None);
        assert_eq!(state.evaluate(t3 + min(60) + CHECK_EVERY, true, Duration::ZERO, true, true, false), None);
        assert_eq!(state.at_the_pc_since.get(), None);
    }

    #[test]
    fn another_card_waits_without_resetting_time_at_pc() {
        let state = State::default();
        let t0 = SystemTime::UNIX_EPOCH + min(1000);
        state.evaluate(t0, true, Duration::ZERO, true, false, false);
        let t1 = t0 + CHECK_EVERY;
        assert_eq!(tick_for(&state, t1, min(89)), None);
        // At 90 min another corner card is visible: deferred, not reset
        let t90 = t1 + AT_THE_PC_FOR;
        assert_eq!(state.evaluate(t90, true, Duration::ZERO, true, false, true), None);
        assert!(state.at_the_pc_since.get().is_some());
        // As soon as the other card closes, the break is offered
        assert_eq!(state.evaluate(t90 + CHECK_EVERY, true, Duration::ZERO, true, false, false), Some(AT_THE_PC_FOR + CHECK_EVERY));
    }

    #[test]
    fn paused_pomodoro_does_not_suppress_break_reminder() {
        let mut tracker = crate::pomodoro::Tracker::new(0, None, crate::pomodoro::Plan::default());
        assert!(!is_busy(false, None));
        assert!(is_busy(true, None));
        assert!(is_busy(false, Some(&tracker)));
        tracker.pause(60_000);
        assert!(!is_busy(false, Some(&tracker)));
        assert!(is_busy(true, Some(&tracker)));
    }
}
