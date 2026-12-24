// In release builds, don't open a console window next to the app
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
use slint::{CloseRequestResponse, ComponentHandle, SharedString, Timer, TimerMode};

/// Diagnostic message, to the console and to the log file (see log.rs).
/// Defined before the modules so they can all use it.
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}

mod auto_pomodoro;
mod autostart;
mod break_reminder;
mod brightness;
mod dpi;
mod foreground;
mod i18n;
mod keyboard_hook;
mod log;
mod plan_editor;
mod pomodoro;
mod power;
mod reminder;
mod schedule;
mod screen;
mod session;
mod settings;
mod sharing;
mod single_instance;
mod sync;
mod taskbar;
mod time_format;
mod tray;
mod updater;

use reminder::Reminder;
use session::{LockSession, SessionKind};

// Brings in the Rust types generated from ui/app.slint (`MainWindow`, `LockWindow`, `CoverWindow`)
slint::include_modules!();

/// At most 3 digits (so up to 999 minutes)
const MAX_DIGITS: usize = 3;

/// Requests coming from outside the main window: the tray icon and its menu, or a second copy
/// of the app being started
#[derive(Clone, Debug)]
pub enum Action {
    Open,
    Start(u64),
    TogglePomodoro,
    TogglePause,
    ToggleAutoPomodoro,
    ToggleSync,
    ToggleAutostart,
    InstallUpdate,
    Quit,
    /// From the network thread: something a paired device said
    Sync(sync::Event),
    /// From the updater thread: a newer release is available, failed, or ready to restart
    Update(updater::Event),
}

/// Everything the app keeps while it runs, mostly hidden in the notification area
struct App {
    window: MainWindow,
    // The running detox, if any. Dropping it closes the lock screen.
    session: RefCell<Option<LockSession>>,
    // The Pomodoro mode, while it's on
    pomodoro: RefCell<Option<PomodoroRun>>,
    // Syncing with paired devices
    sharing: sharing::Sharing,
    settings: RefCell<settings::Settings>,
    // The card offering the day's first Pomodoro, while it counts down (see auto_pomodoro.rs)
    offer: RefCell<Option<auto_pomodoro::Offer>>,
    // The break offered after a long stretch at the PC
    break_reminder: break_reminder::State,
    // Detoxes at set times
    schedule: schedule::State,
    tray: Option<tray::Tray>,
    _preview_timer: Timer,
    _auto_pomodoro_timer: Timer,
    _break_reminder_timer: Timer,
    // Set once the app exists (see `main`): the Schedule tab's callbacks need it
    _schedule_timer: RefCell<Option<Timer>>,
    _update_timer: Timer,
    update_available: RefCell<Option<updater::UpdateInfo>>,
}

struct PomodoroRun {
    tracker: pomodoro::Tracker,
    // Ticks the cycle every second
    _timer: Timer,
    // The "Break in 1 minute" card, while it's shown
    reminder: Option<Reminder>,
    // Auto-pauses when Windows is locked (Win+L / lock key) for a few seconds
    lock_pause: pomodoro::LockPause,
}

thread_local! {
    // The app lives on the UI thread; actions reach it through here
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// Runs `action` on the UI thread. Can be called from any thread.
pub fn dispatch(action: Action) {
    let _ = slint::invoke_from_event_loop(move || with_app(|app| handle(app, action)));
}

/// Shows a sample corner reminder card for 15 s (or until clicked) without starting any session.
fn preview_card(kind: &str) -> Result<(), slint::PlatformError> {
    let quit = || {
        let _ = slint::quit_event_loop();
    };
    let _card = match kind {
        "start" => Reminder::ask(
            reminder::Tone::Pomodoro,
            i18n::pick("Pomodoro starting", "Pomodoro in avvio"),
            "",
            i18n::pick(
                "Starts in 25 s, on paired devices too.",
                "Parte tra 25 s, anche sui dispositivi abbinati.",
            ),
            (i18n::pick("Start now", "Avvia ora"), quit),
            (i18n::pick("Not today", "Non oggi"), quit),
        )?,
        "detox" | "schedule" => Reminder::ask(
            reminder::Tone::Detox,
            i18n::pick("Detox at 13:00", "Detox alle 13:00"),
            "30 min",
            i18n::pick(
                "Starts in 60 s (30 min).",
                "Parte tra 60 s (30 min).",
            ),
            (i18n::pick("Start now", "Avvia ora"), quit),
            (i18n::pick("Skip", "Salta"), quit),
        )?,
        "break" => Reminder::ask(
            reminder::Tone::Detox,
            i18n::pick("At the PC for 1 h 30 min", "Al PC da 1 h 30 min"),
            "10 min",
            i18n::pick("Time for a 10-minute break?", "Che ne dici di una pausa di 10 minuti?"),
            (i18n::pick("Take a break", "Fai una pausa"), quit),
            (i18n::pick("Later", "Più tardi"), quit),
        )?,
        _ => Reminder::show(
            i18n::pick(
                "Save your work: the screen will lock for a 5-minute break.",
                "Salva il tuo lavoro: lo schermo si bloccherà per una pausa di 5 min.",
            ),
            "5 min",
        )?,
    };
    Timer::single_shot(Duration::from_secs(15), quit);
    slint::run_event_loop()
}

fn with_app(f: impl FnOnce(&Rc<App>)) {
    // Clone the Rc out first, so `f` is free to use APP again
    if let Some(app) = APP.with(|slot| slot.borrow().clone()) {
        f(&app);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // UI preview helper: shows a single corner reminder card for 15 s (or until clicked) without
    // touching the running tray app, locks or Sync. Usage: `--preview-card [pomodoro|start|detox|break]`.
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--preview-card") {
        let kind = args.get(pos + 1).map(String::as_str).unwrap_or("pomodoro");
        return preview_card(kind);
    }

    // Held until main returns. A second copy just asks this one to show its window, then exits.
    let instance = match single_instance::SingleInstance::acquire() {
        Ok(instance) => instance,
        Err(single_instance::AlreadyRunning) => {
            single_instance::show_running_instance();
            return Ok(());
        }
    };

    log::start();
    // A release build has no console, so a panic would leave no trace; and the app may not get
    // to restore the taskbars if it goes down (a panic inside a Windows callback aborts it)
    std::panic::set_hook(Box::new(|info| {
        log!("[panic] {info}");
        taskbar::recover_after_panic();
    }));

    // If a previous run was closed abruptly during a detox, give the screen its brightness and
    // the taskbars back
    brightness::recover();
    taskbar::recover();

    // Started with Windows: stay in the system tray until the user opens the window
    let background = std::env::args().any(|arg| arg == autostart::BACKGROUND_FLAG);

    let window = MainWindow::new()?;
    window.global::<L>().set_it(i18n::is_italian());
    let settings = settings::Settings::load();
    let tray = tray::Tray::new(autostart::is_enabled(), settings.auto_pomodoro)
        .inspect_err(|e| log!("Could not create the tray icon: {e}"))
        .ok();
    setup_main_window(&window, tray.is_some());

    // The clock moves on while the window is open: keep "Unlocks at …" and "First break at …" current
    let preview_timer = Timer::default();
    preview_timer.start(TimerMode::Repeated, Duration::from_secs(5), || {
        with_app(|app| {
            update_unlock_preview(&app.window);
            update_pomodoro_view(app);
            sharing::update_view(app);
        })
    });

    // Check for a newer GitHub release shortly after startup, then every 12 hours
    Timer::single_shot(Duration::from_secs(10), || {
        updater::check_in_background(|event| dispatch(Action::Update(event)));
    });
    let update_timer = Timer::default();
    update_timer.start(TimerMode::Repeated, Duration::from_secs(12 * 3600), || {
        updater::check_in_background(|event| dispatch(Action::Update(event)));
    });

    let app = Rc::new(App {
        window,
        session: RefCell::default(),
        pomodoro: RefCell::default(),
        sharing: sharing::Sharing::load(),
        settings: RefCell::new(settings),
        offer: RefCell::default(),
        break_reminder: break_reminder::State::default(),
        schedule: schedule::State::default(),
        tray,
        _preview_timer: preview_timer,
        _auto_pomodoro_timer: auto_pomodoro::start_checking(),
        _break_reminder_timer: break_reminder::start_checking(),
        _schedule_timer: RefCell::default(),
        _update_timer: update_timer,
        update_available: RefCell::default(),
    });
    app.window.set_auto_pomodoro(app.settings.borrow().auto_pomodoro);
    {
        let mut settings = app.settings.borrow_mut();
        if !settings.changelog_notes.is_empty()
            && updater::version_matches(&settings.changelog_version, env!("CARGO_PKG_VERSION"))
        {
            app.window.set_changelog_version(settings.changelog_version.clone().into());
            app.window.set_changelog_notes(settings.changelog_notes.clone().into());
        } else if !settings.changelog_version.is_empty()
            && !updater::is_newer(&settings.changelog_version, env!("CARGO_PKG_VERSION"))
        {
            // Stale notes from an older/skipped version: clear them quietly
            settings.changelog_version.clear();
            settings.changelog_notes.clear();
            settings.save();
        }
    }
    APP.with(|slot| *slot.borrow_mut() = Some(app.clone()));
    update_pomodoro_view(&app);
    sharing::setup(&app);
    plan_editor::setup(&app);
    *app._schedule_timer.borrow_mut() = Some(schedule::setup(&app));
    instance.listen_for_show_requests(|| dispatch(Action::Open));

    // Without a tray icon there would be no way to reach a hidden window, so then it opens anyway
    if background && app.tray.is_some() {
        log!("[app] started in the background");
    } else {
        show_window(&app);
    }
    drop(app);
    // Keeps running with every window hidden, until Quit is chosen from the tray menu
    slint::run_event_loop_until_quit()?;

    // Drop the app now (this removes the tray icon), while the UI thread is still alive
    APP.with(|slot| slot.borrow_mut().take());
    Ok(())
}

fn handle(app: &Rc<App>, action: Action) {
    // Paired devices are heard even during a detox (sharing.rs holds back what must wait)
    if let Action::Sync(event) = action {
        return sharing::on_event(app, event);
    }
    if let Action::Update(event) = action {
        return handle_update_event(app, event);
    }
    log!("[app] action {action:?} (window visible: {})", app.window.window().is_visible());
    // Nothing from outside may interfere with a running detox
    if app.session.borrow().is_some() {
        return;
    }
    match action {
        Action::Open => show_window(app),
        // The tray menu doesn't offer it during a Pomodoro, but a click may be on its way
        Action::Start(_) if app.pomodoro.borrow().is_some() => {}
        Action::Start(minutes) => start_detox(app, Duration::from_secs(minutes * 60)),
        Action::TogglePomodoro => toggle_pomodoro(app),
        Action::TogglePause => toggle_pause(app),
        Action::ToggleAutoPomodoro => auto_pomodoro::toggle(app),
        Action::ToggleSync => sharing::toggle(app),
        Action::ToggleAutostart => toggle_autostart(app),
        Action::InstallUpdate => install_update(app),
        Action::Quit => {
            let _ = slint::quit_event_loop();
        }
        Action::Sync(_) | Action::Update(_) => unreachable!("handled above"),
    }
}

fn handle_update_event(app: &Rc<App>, event: updater::Event) {
    match event {
        updater::Event::Available(info) => {
            app.window.set_update_version(info.version.clone().into());
            app.window.set_update_error(SharedString::new());
            if let Some(tray) = &app.tray {
                tray.set_update_available(&info.version);
            }
            *app.update_available.borrow_mut() = Some(info);
        }
        updater::Event::Failed(err) => {
            app.window.set_update_busy(false);
            let msg = if i18n::is_italian() {
                format!("Aggiornamento non riuscito: {err}")
            } else {
                format!("Update failed: {err}")
            };
            app.window.set_update_error(msg.into());
        }
        updater::Event::ReadyToQuit => {
            log!("[updater] closing to complete update");
            let _ = slint::quit_event_loop();
        }
    }
}

fn install_update(app: &Rc<App>) {
    if app.session.borrow().is_some() || app.window.get_update_busy() {
        return;
    }
    let Some(info) = app.update_available.borrow().clone() else { return };
    if !info.notes.is_empty() {
        let mut settings = app.settings.borrow_mut();
        settings.changelog_version = info.version.clone();
        settings.changelog_notes = info.notes.clone();
        settings.save();
    }
    app.window.set_update_busy(true);
    app.window.set_update_error(SharedString::new());
    updater::install_in_background(info, |event| dispatch(Action::Update(event)));
}

fn dismiss_changelog(app: &Rc<App>) {
    app.window.set_changelog_version(SharedString::new());
    app.window.set_changelog_notes(SharedString::new());
    let mut settings = app.settings.borrow_mut();
    settings.changelog_version.clear();
    settings.changelog_notes.clear();
    settings.save();
}

/// One of the corner cards is shown: the others wait, so they never pile up
fn card_shown(app: &App) -> bool {
    app.offer.borrow().is_some()
        || app.break_reminder.card_shown()
        || app.schedule.card_shown()
        || app.sharing.card_shown()
        || app.pomodoro.borrow().as_ref().is_some_and(|run| run.reminder.is_some())
}

fn toggle_autostart(app: &App) {
    let enable = !autostart::is_enabled();
    match autostart::set_enabled(enable) {
        Ok(()) => log!("[autostart] start with Windows turned {}", if enable { "on" } else { "off" }),
        Err(e) => log!("[autostart] couldn't change start with Windows: {e}"),
    }
    if let Some(tray) = &app.tray {
        tray.set_autostart(autostart::is_enabled());
    }
}

fn setup_main_window(window: &MainWindow, has_tray: bool) {
    let weak = window.as_weak();
    window.on_minutes_edited(move |text| {
        let Some(window) = weak.upgrade() else { return };
        // Digits only (pasted text included), at most MAX_DIGITS
        let clean: String = text.chars().filter(char::is_ascii_digit).take(MAX_DIGITS).collect();
        if clean != text.as_str() {
            window.set_minutes_text(clean.into());
        }
        window.set_error_text(SharedString::new());
        update_unlock_preview(&window);
    });

    window.on_start_clicked(|| {
        with_app(|app| {
            if app.pomodoro.borrow().is_some() {
                return app.window.set_error_text(
                    i18n::pick("Stop the Pomodoro to start a detox", "Ferma il Pomodoro per avviare un detox").into(),
                );
            }
            match parse_minutes(&app.window) {
                Some(minutes) => {
                    let duration = Duration::from_secs(minutes * 60);
                    if app.window.get_sync_has_online() && app.window.get_detox_local_only() {
                        start_lock(app, duration, SessionKind::Detox);
                    } else {
                        start_detox(app, duration);
                    }
                }
                None => app.window.set_error_text(
                    i18n::pick("Enter a number of minutes (1 or more)", "Inserisci un numero di minuti (almeno 1)").into(),
                ),
            }
        })
    });
    window.on_pomodoro_clicked(|| with_app(toggle_pomodoro));
    window.on_pause_clicked(|| with_app(toggle_pause));
    window.on_auto_pomodoro_toggled(|| with_app(auto_pomodoro::toggle));
    window.on_update_clicked(|| with_app(install_update));
    window.on_dismiss_changelog(|| with_app(dismiss_changelog));

    // The X hides the window in the notification area instead of quitting.
    // Without a tray icon there would be no way back, so then it quits.
    window.window().on_close_requested(move || {
        if !has_tray {
            let _ = slint::quit_event_loop();
        }
        CloseRequestResponse::HideWindow
    });

    // Windows reports minimizing as a resize to 0x0, and restoring as a resize back
    let minimized = Cell::new(false);
    let weak = window.as_weak();
    window.window().on_winit_window_event(move |window, event| {
        if let EventResult::PreventDefault = dpi::follow_scale_factor(window, event) {
            return EventResult::PreventDefault;
        }
        if let WindowEvent::Resized(size) = event {
            if size.width == 0 || size.height == 0 {
                minimized.set(true);
                // Minimizing sends the window to the notification area too
                if has_tray {
                    let weak = weak.clone();
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some(window) = weak.upgrade() {
                            let _ = window.hide();
                        }
                    });
                }
            } else if minimized.replace(false)
                && let Some(window) = weak.upgrade()
            {
                force_full_repaint(&window);
            }
        }
        EventResult::Propagate
    });

    update_unlock_preview(window);
}

/// Shows the main window (restoring it if it was minimized) and brings it to the front
fn show_window(app: &App) {
    log!("[app] show_window");
    let window = &app.window;
    let _ = window.show();
    window.window().with_winit_window(|w| {
        if w.is_minimized() == Some(true) {
            w.set_minimized(false);
        }
        // This presses a key, which would switch the monitors on while Windows is locked
        if power::desktop_unlocked() {
            w.focus_window();
        }
    });
    force_full_repaint(window);
    update_unlock_preview(window);
}

/// Works around a Slint software-renderer bug on Windows: when a window comes back after being
/// minimized or hidden, only the regions that changed are repainted and the rest stays empty.
/// Flipping `repaint-flip` changes a full-window backdrop invisibly, which forces a full repaint.
fn force_full_repaint(window: &MainWindow) {
    window.set_repaint_flip(!window.get_repaint_flip());
}

fn parse_minutes(window: &MainWindow) -> Option<u64> {
    window.get_minutes_text().parse::<u64>().ok().filter(|&minutes| minutes > 0)
}

/// Shows when the detox would end if started now, e.g. "Unlocks at 21:15"
fn update_unlock_preview(window: &MainWindow) {
    let text = match parse_minutes(window) {
        Some(minutes) => {
            let unlock_at = chrono::Local::now() + Duration::from_secs(minutes * 60);
            let time = time_format::short_time(unlock_at);
            if i18n::is_italian() { format!("Sblocco alle {time}") } else { format!("Unlocks at {time}") }
        }
        None => String::new(),
    };
    window.set_unlock_text(text.into());
}

/// A detox started on this device: paired devices start it too
fn start_detox(app: &Rc<App>, duration: Duration) {
    let ends_at = time_format::now_ms() + duration.as_millis() as u64;
    sharing::publish(app, sync::Shared::Detox { ends_at });
    start_lock(app, duration, SessionKind::Detox);
}

/// Hides the main window and shows the lock screen. When the session ends, the main window comes
/// back only if it was open before (a detox started from the tray menu goes back to the tray).
fn start_lock(app: &Rc<App>, duration: Duration, kind: SessionKind) {
    let reopen = app.window.window().is_visible();
    log!("[app] {kind:?} starting, main window will {}be reopened at the end", if reopen { "" } else { "not " });
    let weak = Rc::downgrade(app);
    let on_end = move || {
        // Called from inside the lock screen's own callbacks: defer, so the session isn't
        // destroyed while one of its callbacks is still running
        let weak = weak.clone();
        Timer::single_shot(Duration::ZERO, move || {
            let Some(app) = weak.upgrade() else { return };
            log!("[app] detox ended, reopen: {reopen}");
            app.session.borrow_mut().take();
            if let Some(tray) = &app.tray {
                tray.set_detox_running(false);
            }
            if reopen {
                show_window(&app);
            }
            // A paired device may have started something meanwhile
            sharing::after_lock(&app);
            update_pomodoro_view(&app);
            sharing::update_view(&app);
        });
    };

    match LockSession::start(duration, kind, on_end) {
        Ok(session) => {
            *app.session.borrow_mut() = Some(session);
            sharing::lock_started(app, duration);
            if let Some(tray) = &app.tray {
                tray.set_detox_running(true);
            }
            let _ = app.window.hide();
        }
        Err(e) => {
            show_window(app);
            let msg = if i18n::is_italian() {
                format!("Impossibile avviare la schermata di blocco: {e}")
            } else {
                format!("Couldn't start the lock screen: {e}")
            };
            app.window.set_error_text(msg.into());
        }
    }
}

/// Starts the Pomodoro mode, or stops it if it's on. Paired devices do the same.
fn toggle_pomodoro(app: &Rc<App>) {
    if app.pomodoro.borrow().is_some() {
        stop_pomodoro(app);
        sharing::publish(app, sync::Shared::Idle);
    } else {
        let start = time_format::now_ms();
        let plan = app.settings.borrow().pomodoro;
        run_pomodoro(app, start, None, plan);
        sharing::publish(app, sync::Shared::Pomodoro { start, paused_at: None, away: false, plan });
    }
}

/// Pauses the Pomodoro, or resumes it. Paired devices do the same.
fn toggle_pause(app: &Rc<App>) {
    let now = time_format::now_ms();
    let shared = {
        let mut slot = app.pomodoro.borrow_mut();
        let Some(run) = slot.as_mut() else { return };
        if run.tracker.paused_at().is_some() {
            run.tracker.resume(now);
            log!("[pomodoro] resumed");
        } else {
            run.tracker.pause(now);
            // Nothing to save the work for now
            run.reminder = None;
            log!("[pomodoro] paused");
        }
        sync::Shared::Pomodoro {
            away: false,
            start: run.tracker.start_ms(),
            paused_at: run.tracker.paused_at(),
            plan: run.tracker.plan(),
        }
    };
    sharing::publish(app, shared);
    update_pomodoro_view(app);
}

/// Runs the Pomodoro that started at `start_ms` (now, or earlier on a paired device), paused
/// since `paused_at` if it is, with the lengths in `plan`.
fn run_pomodoro(app: &Rc<App>, start_ms: u64, paused_at: Option<u64>, plan: pomodoro::Plan) {
    log!("[pomodoro] running, started at {start_ms}, paused at {paused_at:?}, {plan:?}");
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(1), || with_app(pomodoro_tick));
    let tracker = pomodoro::Tracker::new(start_ms, paused_at, plan);
    // Windows may be locked already: that doesn't start again with each change
    let lock_pause = app.pomodoro.borrow().as_ref().map(|run| run.lock_pause).unwrap_or_default();
    let previous = app.pomodoro.replace(Some(PomodoroRun {
        tracker,
        _timer: timer,
        reminder: None,
        lock_pause,
    }));
    // Dropped outside the borrow: this removes its reminder card if it's shown
    drop(previous);
    app.window.set_error_text(SharedString::new());
    app.window.set_pomodoro_editing(false);
    app.window.set_tab(1);
    if let Some(tray) = &app.tray {
        tray.set_pomodoro_running(true);
    }
    pomodoro_tick(app);
}

fn stop_pomodoro(app: &Rc<App>) {
    let stopped = app.pomodoro.take();
    if stopped.is_some() {
        log!("[pomodoro] stopped");
    }
    drop(stopped);
    if let Some(tray) = &app.tray {
        tray.set_pomodoro_running(false);
    }
    update_pomodoro_view(app);
}

fn pomodoro_tick(app: &Rc<App>) {
    let now = time_format::now_ms();
    let unlocked = power::desktop_unlocked();
    let in_break_lock = app.session.borrow().is_some();
    let others_in_use = sharing::others_in_use(app);
    let paused_away = sharing::paused_away(app);

    let waiting;
    let (in_use, lock_change) = {
        let mut slot = app.pomodoro.borrow_mut();
        let Some(run) = slot.as_mut() else { return };
        let in_use = run.lock_pause.in_use(now, unlocked);
        let paused = run.tracker.paused_at().is_some();
        let slept = run.lock_pause.slept(power::uptime_ms(), now, others_in_use);
        let action = match slept {
            pomodoro::Slept::Since(since) if run.tracker.pause_since(since, now) => {
                log!("[pomodoro] the PC slept: auto-paused since {:?}", run.tracker.paused_at());
                Some(pomodoro::LockAction::Pause)
            }
            // Nor may a break start before it's known
            pomodoro::Slept::Unsure if !paused => None,
            _ => pomodoro::lock_action(in_use, unlocked, others_in_use, paused, paused_away, in_break_lock),
        };
        waiting = slept == pomodoro::Slept::Unsure && !paused;
        match action {
            // Already done, from when it fell asleep
            Some(pomodoro::LockAction::Pause) if run.tracker.paused_at().is_some() => run.reminder = None,
            Some(pomodoro::LockAction::Pause) => {
                run.tracker.pause(now);
                run.reminder = None;
                log!("[pomodoro] auto-paused: Windows is locked and no other device is in use");
            }
            Some(pomodoro::LockAction::Resume) => {
                run.tracker.resume(now);
                log!("[pomodoro] auto-resumed because Windows is unlocked");
            }
            None => {}
        }
        let shared = action.map(|action| sync::Shared::Pomodoro {
            start: run.tracker.start_ms(),
            paused_at: run.tracker.paused_at(),
            away: action == pomodoro::LockAction::Pause,
            plan: run.tracker.plan(),
        });
        (in_use, shared)
    };
    sharing::set_in_use(app, in_use);
    if let Some(shared) = lock_change {
        sharing::publish_auto(app, shared);
    }
    if waiting || lock_change.is_some() {
        update_pomodoro_view(app);
        return;
    }

    let event = {
        let mut slot = app.pomodoro.borrow_mut();
        let Some(run) = slot.as_mut() else { return };
        let event = run.tracker.tick(now);
        match event {
            Some(pomodoro::Event::Remind) if unlocked => {
                let minutes = run.tracker.plan().break_length(run.tracker.phase(now).round()).as_secs() / 60;
                let message = if i18n::is_italian() {
                    format!("Salva il tuo lavoro: lo schermo si bloccherà per una pausa di {minutes} min.")
                } else {
                    format!("Save your work: the screen will lock for a {minutes}-minute break.")
                };
                run.reminder = Reminder::show(&message, &format!("{minutes} min"))
                    .inspect_err(|e| log!("[pomodoro] couldn't show the reminder: {e}"))
                    .ok();
            }
            Some(pomodoro::Event::Remind) => {}
            Some(pomodoro::Event::BreakDue(_)) => run.reminder = None,
            Some(pomodoro::Event::Finished) | None => {}
        }
        event
    };
    match event {
        // Not while a detox is on screen (e.g. one started on a paired device): it ends first
        Some(pomodoro::Event::BreakDue(length)) if app.session.borrow().is_none() => {
            log!("[pomodoro] break of {} s", length.as_secs());
            start_lock(app, length, SessionKind::Break);
        }
        // Paired devices get there at the same moment; saying so keeps one that was off from
        // starting it again when it comes back
        Some(pomodoro::Event::Finished) => {
            log!("[pomodoro] all rounds done");
            stop_pomodoro(app);
            sharing::publish(app, sync::Shared::Idle);
            return;
        }
        _ => {}
    }
    update_pomodoro_view(app);
}

/// Shows the state of the Pomodoro in the main window and in the tray icon's tooltip
fn update_pomodoro_view(app: &App) {
    let window = &app.window;
    let slot = app.pomodoro.borrow();
    // The running one's plan, or the one the next Pomodoro started here will have
    let plan = slot.as_ref().map_or_else(|| app.settings.borrow().pomodoro, |run| run.tracker.plan()).sane();
    window.set_plan_work(plan.work as i32);
    window.set_plan_short_break(plan.short_break as i32);
    window.set_plan_long_break(plan.long_break as i32);
    window.set_plan_rounds(plan.rounds as i32);
    window.set_plan_total(plan.total as i32);
    // With a set number of rounds, the dots count those (as the text does), if they fit
    const MAX_DOTS: u32 = 8;
    let dots = match plan.total {
        0 => plan.rounds,
        total if total <= MAX_DOTS => total,
        _ => 0,
    };
    window.set_pomodoro_dots(dots as i32);
    let dot = |phase: &pomodoro::Phase| if plan.total == 0 { phase.round() } else { phase.number() } as i32;
    let it = i18n::is_italian();
    let round_text = |phase: &pomodoro::Phase| match plan.total {
        0 => {
            if it {
                format!("Ciclo {} di {}", phase.round(), plan.rounds)
            } else {
                format!("Round {} of {}", phase.round(), plan.rounds)
            }
        }
        total => {
            if it {
                format!("Ciclo {} di {total}", phase.number())
            } else {
                format!("Round {} of {total}", phase.number())
            }
        }
    };
    let tooltip = match slot.as_ref() {
        Some(run) => {
            let phase = run.tracker.phase(time_format::now_ms());
            let round = phase.round();
            let paused = run.tracker.paused_at().is_some();
            window.set_pomodoro_running(true);
            window.set_pomodoro_paused(paused);
            window.set_pomodoro_round(dot(&phase));
            window.set_pomodoro_round_text(round_text(&phase).into());
            if let Some(tray) = &app.tray {
                tray.set_pomodoro_paused(paused);
            }
            match phase {
                pomodoro::Phase::Work { remaining, .. } if paused => {
                    window.set_pomodoro_time(time_format::countdown(remaining).into());
                    window.set_pomodoro_caption(i18n::pick("paused", "in pausa").into());
                    window.set_pomodoro_info(i18n::pick("Resume when you're ready", "Riprendi quando sei pronto").into());
                    i18n::pick("Digital Detox - Pomodoro paused", "Digital Detox - Pomodoro in pausa").into()
                }
                pomodoro::Phase::Work { remaining, .. } => {
                    let break_minutes = plan.break_length(round).as_secs() / 60;
                    window.set_pomodoro_time(time_format::countdown(remaining).into());
                    let caption = if it {
                        if break_minutes == 1 {
                            "alla pausa di 1 minuto".to_string()
                        } else {
                            format!("alla pausa di {break_minutes} minuti")
                        }
                    } else {
                        format!("until your {break_minutes}-minute break")
                    };
                    window.set_pomodoro_caption(caption.into());
                    let break_at = time_format::short_time(chrono::Local::now() + remaining);
                    let info = if it { format!("Pausa alle {break_at}") } else { format!("Break at {break_at}") };
                    window.set_pomodoro_info(info.into());
                    let minutes = remaining.as_secs().div_ceil(60);
                    let round_lc = round_text(&phase).to_lowercase();
                    if it {
                        format!("Digital Detox - Pomodoro, {round_lc}, pausa tra {minutes} min")
                    } else {
                        format!("Digital Detox - Pomodoro, {round_lc}, break in {minutes} min")
                    }
                }
                pomodoro::Phase::Break { remaining, .. } => {
                    window.set_pomodoro_time(time_format::countdown(remaining).into());
                    window.set_pomodoro_caption(i18n::pick("of break left", "di pausa rimasti").into());
                    let back_at = time_format::short_time(chrono::Local::now() + remaining);
                    let info = if plan.total != 0 && phase.number() == plan.total {
                        if it { format!("Fine alle {back_at}") } else { format!("Done at {back_at}") }
                    } else if it {
                        format!("Prossimo ciclo alle {back_at}")
                    } else {
                        format!("Next round at {back_at}")
                    };
                    window.set_pomodoro_info(info.into());
                    i18n::pick("Digital Detox - Pomodoro break", "Digital Detox - Pausa Pomodoro").into()
                }
                // Stopped at the next tick
                pomodoro::Phase::Done => {
                    window.set_pomodoro_time(time_format::countdown(Duration::ZERO).into());
                    window.set_pomodoro_caption(i18n::pick("all rounds done", "tutti i cicli completati").into());
                    window.set_pomodoro_info(SharedString::new());
                    "Digital Detox".into()
                }
            }
        }
        None => {
            let first = pomodoro::Phase::Work { round: 1, number: 1, remaining: plan.work_length() };
            window.set_pomodoro_running(false);
            window.set_pomodoro_paused(false);
            window.set_pomodoro_round(1);
            window.set_pomodoro_round_text(round_text(&first).into());
            window.set_pomodoro_time(time_format::countdown(plan.work_length()).into());
            let first_break = plan.break_length(1).as_secs() / 60;
            let caption = if it {
                format!("di concentrazione, poi pausa di {first_break} min")
            } else {
                format!("of focus, then a {first_break}-minute break")
            };
            window.set_pomodoro_caption(caption.into());
            let break_at = time_format::short_time(chrono::Local::now() + plan.work_length());
            let info = if it { format!("Prima pausa alle {break_at}") } else { format!("First break at {break_at}") };
            window.set_pomodoro_info(info.into());
            "Digital Detox".into()
        }
    };
    if let Some(tray) = &app.tray {
        tray.set_tooltip(&tooltip);
    }
}
