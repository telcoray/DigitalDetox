//! "Start on its own each day": on the first use of the PC each day, the Pomodoro starts by
//! itself, so it doesn't depend on remembering it. A card in the corner counts down first,
//! with "Start now" and "Not today".
//!
//! Paired devices follow it like any other Pomodoro started here (the user's choice). The phone's
//! own daily Pomodoro works the other way: it stays on the phone.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{Timer, TimerMode};

use crate::reminder::Reminder;
use crate::{App, i18n, power, time_format};

/// How often to look whether the PC is being used
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// How long the card waits before the Pomodoro starts
const COUNTDOWN: Duration = Duration::from_secs(30);
/// The PC counts as in use if the mouse or keyboard was touched this recently
const IN_USE: Duration = Duration::from_secs(60);
/// A day starts at 5:00, so working past midnight still belongs to the evening before
const DAY_STARTS_AT_HOUR: i64 = 5;

/// The card, while it's counting down
pub struct Offer {
    card: Reminder,
    starts_at: Instant,
    _timer: Timer,
}

/// Starts looking for the first use of the day. The checks stop when the timer is dropped.
pub fn start_checking() -> Timer {
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, CHECK_EVERY, || crate::with_app(check));
    timer
}

/// "Start on its own each day", in the Pomodoro tab or the tray menu
pub fn toggle(app: &Rc<App>) {
    let mut settings = app.settings.borrow_mut();
    settings.auto_pomodoro = !settings.auto_pomodoro;
    settings.save();
    log!("[auto-pomodoro] turned {}", if settings.auto_pomodoro { "on" } else { "off" });
    app.window.set_auto_pomodoro(settings.auto_pomodoro);
    if let Some(tray) = &app.tray {
        tray.set_auto_pomodoro(settings.auto_pomodoro);
    }
    drop(settings);
    if !app.settings.borrow().auto_pomodoro {
        cancel(app);
    }
}

fn today() -> String {
    day_of(chrono::Local::now().naive_local())
}

fn day_of(time: chrono::NaiveDateTime) -> String {
    (time - chrono::Duration::hours(DAY_STARTS_AT_HOUR)).format("%Y-%m-%d").to_string()
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Wait,
    MarkDone,
    Offer,
}

/// Pure decision for `check`: whether to wait, mark today as already handled, or show the card.
#[allow(clippy::too_many_arguments)]
fn decide(
    enabled: bool,
    last_day: &str,
    today: &str,
    has_pomodoro: bool,
    paused_day: Option<&str>,
    session_active: bool,
    card_shown: bool,
    idle: Duration,
    unlocked: bool,
) -> Decision {
    if !enabled || last_day == today {
        return Decision::Wait;
    }
    let stale_pause = paused_day.is_some_and(|day| day != today);
    // Already started today, by hand or by a paired device: nothing left to offer. One left
    // paused since an earlier day doesn't count: today's replaces it.
    if has_pomodoro && !stale_pause {
        return Decision::MarkDone;
    }
    if session_active || card_shown || idle > IN_USE || !unlocked {
        return Decision::Wait;
    }
    Decision::Offer
}

fn check(app: &Rc<App>) {
    let today = today();
    let (enabled, last_day) = {
        let settings = app.settings.borrow();
        (settings.auto_pomodoro, settings.auto_pomodoro_day.clone())
    };
    let has_pomodoro = app.pomodoro.borrow().is_some();
    let paused_day = app.pomodoro.borrow().as_ref().and_then(|run| run.tracker.paused_at()).and_then(day_of_ms);
    match decide(
        enabled,
        &last_day,
        &today,
        has_pomodoro,
        paused_day.as_deref(),
        app.session.borrow().is_some(),
        crate::card_shown(app),
        power::idle_time(),
        power::desktop_unlocked(),
    ) {
        Decision::Wait => {}
        Decision::MarkDone => mark_done(app, today),
        Decision::Offer => {
            mark_done(app, today);
            offer(app);
        }
    }
}

/// A Pomodoro paused on an earlier day and never resumed
fn left_paused(app: &App, today: &str) -> bool {
    let paused_at = app.pomodoro.borrow().as_ref().and_then(|run| run.tracker.paused_at());
    paused_at.is_some_and(|ms| day_of_ms(ms).is_some_and(|day| day != today))
}

fn day_of_ms(ms: u64) -> Option<String> {
    let time = chrono::DateTime::from_timestamp_millis(i64::try_from(ms).ok()?)?;
    Some(day_of(time.with_timezone(&chrono::Local).naive_local()))
}

/// Offered (or running) today: not again until tomorrow, even after a restart
fn mark_done(app: &App, today: String) {
    let mut settings = app.settings.borrow_mut();
    settings.auto_pomodoro_day = today;
    settings.save();
}

fn offer(app: &Rc<App>) {
    log!("[auto-pomodoro] first use of the day, offering a Pomodoro");
    // The buttons act on the next loop iteration: the card is closed from inside its own callback
    let card = Reminder::ask(
        i18n::pick("Pomodoro starting", "Pomodoro in avvio"),
        "",
        &countdown_text(COUNTDOWN),
        (i18n::pick("Start now", "Avvia ora"), || Timer::single_shot(Duration::ZERO, || crate::with_app(start))),
        (i18n::pick("Not today", "Non oggi"), || Timer::single_shot(Duration::ZERO, || crate::with_app(cancel))),
    );
    let card = match card {
        Ok(card) => card,
        Err(e) => return log!("[auto-pomodoro] couldn't show the card: {e}"),
    };
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(1), || crate::with_app(tick));
    *app.offer.borrow_mut() = Some(Offer { card, starts_at: Instant::now() + COUNTDOWN, _timer: timer });
}

fn countdown_text(left: Duration) -> String {
    let secs = left.as_secs_f32().ceil() as u64;
    if i18n::is_italian() {
        format!("Parte tra {secs} s, anche sui dispositivi abbinati.")
    } else {
        format!("Starts in {secs} s, on paired devices too.")
    }
}

fn tick(app: &Rc<App>) {
    // Started some other way meanwhile (the tab, the tray, a paired device). Deferred, like
    // `start` below: dropping the offer stops the timer this tick runs from.
    let started = app.pomodoro.borrow().is_some() && !left_paused(app, &today());
    if started || app.session.borrow().is_some() {
        Timer::single_shot(Duration::ZERO, || crate::with_app(|app| drop(app.offer.take())));
        return;
    }
    let left = match app.offer.borrow().as_ref() {
        Some(offer) => offer.starts_at.saturating_duration_since(Instant::now()),
        None => return,
    };
    if left.is_zero() {
        Timer::single_shot(Duration::ZERO, || crate::with_app(start));
        return;
    }
    if let Some(offer) = app.offer.borrow().as_ref() {
        offer.card.set_message(&countdown_text(left));
    }
}

fn start(app: &Rc<App>) {
    let stale = left_paused(app, &today());
    let started = app.pomodoro.borrow().is_some() && !stale;
    if app.offer.take().is_none() || started || app.session.borrow().is_some() {
        return;
    }
    if stale {
        // Replaced, here and on the paired devices that followed it, by today's
        log!("[auto-pomodoro] replacing a Pomodoro left paused since an earlier day");
    }
    log!("[auto-pomodoro] starting");
    let start = time_format::now_ms();
    let plan = app.settings.borrow().pomodoro;
    crate::run_pomodoro(app, start, None, plan);
    crate::sharing::publish(app, crate::sync::Shared::Pomodoro { start, paused_at: None, plan });
}

pub fn cancel(app: &Rc<App>) {
    if app.offer.take().is_some() {
        log!("[auto-pomodoro] not today");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn the_day_starts_at_five() {
        assert_eq!(day_of(at("2026-11-19 09:00")), "2026-11-19");
        assert_eq!(day_of(at("2026-11-19 05:00")), "2026-11-19");
        // Still the evening before
        assert_eq!(day_of(at("2026-11-20 01:30")), "2026-11-19");
    }

    #[test]
    fn a_pause_is_dated_in_local_time() {
        use chrono::TimeZone;
        let evening = chrono::Local.with_ymd_and_hms(2026, 11, 19, 22, 0, 0).unwrap();
        let ms = evening.timestamp_millis() as u64;
        assert_eq!(day_of_ms(ms).as_deref(), Some("2026-11-19"));
    }

    #[test]
    fn offers_on_first_use_and_replaces_stale_pause() {
        let active = Duration::from_secs(5);
        // First use today -> Offer
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", false, None, false, false, active, true), Decision::Offer);
        // Already offered today -> Wait
        assert_eq!(decide(true, "2026-11-20", "2026-11-20", false, None, false, false, active, true), Decision::Wait);
        // Running Pomodoro today -> MarkDone (don't offer)
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", true, None, false, false, active, true), Decision::MarkDone);
        // Paused earlier today -> MarkDone (keep today's paused Pomodoro)
        assert_eq!(
            decide(true, "2026-11-19", "2026-11-20", true, Some("2026-11-20"), false, false, active, true),
            Decision::MarkDone
        );
        // Left paused since an earlier day (e.g. 01:25 before 05:00) -> Offer (replaces it)
        assert_eq!(
            decide(true, "2026-11-19", "2026-11-20", true, Some("2026-11-19"), false, false, active, true),
            Decision::Offer
        );
        // Locked, idle, in a detox, or another card shown -> Wait (don't burn today's offer)
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", false, None, false, false, active, false), Decision::Wait);
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", false, None, false, false, Duration::from_secs(90), true), Decision::Wait);
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", false, None, true, false, active, true), Decision::Wait);
        assert_eq!(decide(true, "2026-11-19", "2026-11-20", false, None, false, true, active, true), Decision::Wait);
    }
}
