//! One detox session: the lock screen, the overlays on the other monitors, the countdown
//! timer, the keyboard hook and the gradual dimming of the screen.
//! Everything is torn down when the `LockSession` is dropped.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{CloseRequestResponse, ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::brightness;
use crate::dpi;
use crate::foreground::ForegroundGuard;
use crate::i18n;
use crate::keyboard_hook::KeyboardHook;
use crate::taskbar::{self, HiddenTaskbars};
use crate::power::{self, KeepSystemAwake};
use crate::screen::{self, ScreenControl, Shade};
use crate::{CoverWindow, L, LockWindow};

const MESSAGES_EN: [&str; 10] = [
    "Step away from the screen for a bit.",
    "Stretch your legs and grab some water.",
    "Look out the window and rest your eyes.",
    "Nothing on the screen needs you right now.",
    "Stand up, move around, shake off the chair.",
    "Take a few minutes off. Everything will still be here.",
    "Give your eyes and neck a break.",
    "Good time for a coffee, tea, or a quick walk.",
    "No tabs, no feeds, no notifications for a while.",
    "A short break now saves an hour of fatigue later.",
];

const MESSAGES_IT: [&str; 10] = [
    "Allontanati dallo schermo per un po'.",
    "Sgranchisciti le gambe e bevi un bicchiere d'acqua.",
    "Guarda fuori dalla finestra e riposa gli occhi.",
    "Niente sullo schermo ha bisogno di te adesso.",
    "Alzati dalla sedia e muoviti un paio di minuti.",
    "Prenditi qualche minuto. Tutto il resto può aspettare.",
    "Dai una pausa a occhi, collo e spalle.",
    "Ottimo momento per un caffè, un tè o due passi.",
    "Niente schede, feed o notifiche per un po'.",
    "Una pausa breve adesso vale un'ora di lucidità dopo.",
];

/// A detox chosen by the user, or a break of the Pomodoro mode: same lock screen, other words
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SessionKind {
    Detox,
    Break,
}

/// Ctrl+Shift+X must be pressed this many times, each within `EMERGENCY_WINDOW` of the previous one
const EMERGENCY_PRESSES: u32 = 3;
const EMERGENCY_WINDOW: Duration = Duration::from_secs(2);
/// How long "Detox Complete!" stays before the lock screen closes
const COMPLETE_FOR: Duration = Duration::from_millis(1500);

pub struct LockSession {
    window: LockWindow,
    // Overlays for the secondary monitors, created once the lock screen exists (see `start`).
    // Rc<RefCell<..>>: shared with the timer and the setup code, and mutable from either.
    covers: Rc<RefCell<Vec<CoverWindow>>>,
    _timer: Timer,
    // Blocks Win, Alt+Tab & co. from when the lock screen appears until the session ends
    _hook: Rc<RefCell<Option<KeyboardHook>>>,
    // The PC doesn't sleep during the detox while unlocked; paused on the Windows lock screen
    _awake: Rc<RefCell<KeepSystemAwake>>,
    // No taskbar (nor Start button) to click during the detox. Shared with the timer, which
    // hides it again when Start brings it back. None until the lock screen appears.
    _taskbars: Rc<RefCell<Option<HiddenTaskbars>>>,
}

impl LockSession {
    /// Shows the lock screen for `duration`. If Windows itself is locked, the time runs but the
    /// lock screen only appears once it's unlocked: opening it (winit presses Alt to bring a
    /// full-screen window to the front) would switch the monitors back on.
    ///
    /// `on_end` is called when the session should be closed: shortly after the timer runs out
    /// (`COMPLETE_FOR`), or after a confirmed emergency exit.
    pub fn start(duration: Duration, kind: SessionKind, on_end: impl Fn() + 'static) -> Result<Self, slint::PlatformError> {
        let on_end: Rc<dyn Fn()> = Rc::new(on_end);
        // Instant is a monotonic clock: unaffected by clock changes or daylight saving time
        let end = Instant::now() + duration;

        let window = LockWindow::new()?;
        window.global::<L>().set_it(i18n::is_italian());
        let covers: Rc<RefCell<Vec<CoverWindow>>> = Rc::default();

        if kind == SessionKind::Break {
            window.set_heading(i18n::pick("Time for a Break", "Tempo di una pausa").into());
            window.set_in_progress_text(i18n::pick("Pomodoro Break in Progress", "Pausa Pomodoro in corso").into());
            window.set_complete_text(i18n::pick("Break Over!", "Pausa terminata!").into());
            window.set_confirm_prompt(
                i18n::pick(
                    "Are you sure you want to end your break early?\nYour progress will be lost.",
                    "Vuoi davvero terminare la pausa in anticipo?\nI progressi andranno persi.",
                )
                .into(),
            );
            window.set_confirm_yes(i18n::pick("Yes, end break", "Sì, termina pausa").into());
        }
        window.set_motivation(random_message().into());
        let unlock_at = crate::time_format::long_time(chrono::Local::now() + duration);
        let unlock_text = if i18n::is_italian() {
            format!("Sblocco alle: {unlock_at}")
        } else {
            format!("Unlocks at: {unlock_at}")
        };
        window.set_unlock_text(unlock_text.into());
        update_display(&window, &[], end, duration);

        // Ignore Alt+F4 and other close requests: the window closes only when the detox ends
        window.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
        window.on_exit_requested({
            let on_end = on_end.clone();
            let weak = window.as_weak();
            move || {
                // Checked again: a paired device may have used the last one meanwhile
                let mut allowed = false;
                crate::with_app(|app| allowed = crate::sharing::use_exit(app));
                if allowed {
                    on_end();
                } else if let Some(window) = weak.upgrade() {
                    window.set_confirm_visible(false);
                    window.set_emergency_visible(false);
                    window.set_status_message(no_exits_left().into());
                }
            }
        });
        setup_emergency_exit(&window);
        keep_focus(&window);

        // Gradual switching off of the screen (see screen.rs)
        let screen = Rc::new(RefCell::new(ScreenControl::new()));
        window.on_turn_off_screen({
            let weak = window.as_weak();
            let covers = covers.clone();
            let screen = screen.clone();
            move || {
                if let Some(window) = weak.upgrade() {
                    let shade = screen.borrow_mut().turn_off_now();
                    apply_shade(&window, &covers.borrow(), shade);
                }
            }
        });
        window.on_more_time({
            let weak = window.as_weak();
            let screen = screen.clone();
            move || {
                screen.borrow_mut().more_time();
                if let Some(window) = weak.upgrade() {
                    window.set_more_time_visible(false);
                }
            }
        });

        // Same approach as the C# version: tick every 250 ms and recompute from the end time
        let timer = Timer::default();
        let weak = window.as_weak();
        let timer_covers = covers.clone();
        let foreground = ForegroundGuard::default();
        let taskbars: Rc<RefCell<Option<HiddenTaskbars>>> = Rc::default();
        let timer_taskbars = taskbars.clone();
        let hook: Rc<RefCell<Option<KeyboardHook>>> = Rc::default();
        let present = {
            let weak = window.as_weak();
            let covers = covers.clone();
            let taskbars = taskbars.clone();
            let hook = hook.clone();
            move || match weak.upgrade() {
                Some(window) => present(&window, &covers, &taskbars, &hook),
                None => Ok(()),
            }
        };
        let mut presented = power::desktop_unlocked();
        if presented {
            present()?;
        } else {
            log!("[session] Windows is locked: the lock screen will appear when it's unlocked");
        }
        let awake = Rc::new(RefCell::new(KeepSystemAwake::new(presented)));
        let timer_awake = awake.clone();
        // The monitors as they were last covered; None until the first tick
        let mut layout = None;
        timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            let Some(window) = weak.upgrade() else { return };
            if window.get_completed() {
                return;
            }
            let unlocked = power::desktop_unlocked();
            timer_awake.borrow_mut().set_active(unlocked);
            if unlocked && !presented {
                presented = true;
                log!("[session] Windows was unlocked, showing the lock screen");
                if let Err(e) = present() {
                    log!("[session] couldn't show the lock screen: {e}");
                }
            } else if unlocked {
                // Start or another app may have taken the focus (see foreground.rs)
                foreground.check(window.window());
                follow_monitor_changes(&window, &mut timer_covers.borrow_mut(), &mut layout);
                if let Some(taskbars) = timer_taskbars.borrow().as_ref() {
                    taskbars.keep_hidden();
                }
            }
            let covers = timer_covers.borrow();
            if update_display(&window, &covers, end, duration) {
                complete_detox(&window, &covers, on_end.clone());
            } else if unlocked {
                let mut screen = screen.borrow_mut();
                if let Some(shade) = screen.tick(window.window()) {
                    apply_shade(&window, &covers, shade);
                }
                window.set_more_time_visible(screen.offers_more_time());
            }
        });

        Ok(Self {
            window,
            covers,
            _timer: timer,
            _hook: hook,
            _awake: awake,
            _taskbars: taskbars,
        })
    }
}

impl Drop for LockSession {
    fn drop(&mut self) {
        for cover in self.covers.borrow().iter() {
            let _ = cover.hide();
        }
        let _ = self.window.hide();
        // Also covers the emergency exit; does nothing if it was already restored at the end
        brightness::restore();
        // The fields are dropped right after this: the timer stops and the keyboard hook is removed
    }
}

/// Opens the lock screen, covers the other monitors and blocks the shortcuts
fn present(
    window: &LockWindow,
    covers: &Rc<RefCell<Vec<CoverWindow>>>,
    taskbars: &RefCell<Option<HiddenTaskbars>>,
    hook: &RefCell<Option<KeyboardHook>>,
) -> Result<(), slint::PlatformError> {
    *taskbars.borrow_mut() = Some(HiddenTaskbars::hide());

    // Right after the lock screen appears, gently dim it and lower the laptop's brightness:
    // the first signal of "switching off"
    let weak = window.as_weak();
    let dim_covers = covers.clone();
    Timer::single_shot(Duration::from_millis(500), move || {
        if let Some(window) = weak.upgrade() {
            apply_shade(&window, &dim_covers.borrow(), Shade { level: screen::DIM_LEVEL, fade: screen::DIM_FADE });
            if power::desktop_unlocked() {
                brightness::lower();
            }
        }
    });

    // Monitors can only be listed once the native window exists: a zero-delay timer
    // runs this on the next iteration of the event loop, after `show()` below
    let weak = window.as_weak();
    let setup_covers = covers.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(window) = weak.upgrade() {
            cover_secondary_monitors(&window, &mut setup_covers.borrow_mut());
        }
    });

    // If the hook can't be installed the lock screen still works, just without the shortcut blocking
    *hook.borrow_mut() = KeyboardHook::install()
        .inspect_err(|e| log!("Could not install the keyboard hook: {e}"))
        .ok();

    window.window().set_fullscreen(true);
    window.show()
}

/// Refreshes timer and progress bar on every window. Returns true once the time is up.
fn update_display(window: &LockWindow, covers: &[CoverWindow], end: Instant, total: Duration) -> bool {
    let remaining = end.saturating_duration_since(Instant::now());

    let text = crate::time_format::countdown(remaining);
    // The UI lays out each character in its own fixed-width cell, so pass them one by one
    let chars: Vec<SharedString> = text.chars().map(|c| c.to_string().into()).collect();
    let chars = ModelRc::new(VecModel::from(chars));
    for cover in covers {
        cover.set_time_chars(chars.clone());
    }
    window.set_time_chars(chars);

    let progress = 1.0 - remaining.as_secs_f64() / total.as_secs_f64();
    window.set_progress(progress.clamp(0.0, 1.0) as f32);

    remaining.is_zero()
}

fn complete_detox(window: &LockWindow, covers: &[CoverWindow], on_end: Rc<dyn Fn()>) {
    window.set_completed(true);
    window.set_progress(1.0);
    for cover in covers {
        cover.set_completed(true);
    }
    // The detox is over: monitors back on, screen back to full brightness
    power::wake_monitors();
    brightness::restore();
    apply_shade(window, covers, Shade { level: 0.0, fade: Duration::from_millis(600) });
    // Leave "Detox Complete!" on screen just long enough to be seen, then end the session.
    // Longer felt like waiting for the PC (monitors that were off take a few seconds more).
    Timer::single_shot(COMPLETE_FOR, move || on_end());
}

/// Dims, darkens or brightens the lock screen and every cover window together
fn apply_shade(window: &LockWindow, covers: &[CoverWindow], shade: Shade) {
    // Slint durations are milliseconds. The fade is set first, so the level change uses it.
    let fade = shade.fade.as_millis() as i64;
    window.set_shade_fade(fade);
    window.set_shade_level(shade.level);
    for cover in covers {
        cover.set_shade_fade(fade);
        cover.set_shade_level(shade.level);
    }
}

/// Position and size of every monitor, in a stable order
type MonitorLayout = Vec<(i32, i32, u32, u32)>;

fn monitor_layout(window: &LockWindow) -> MonitorLayout {
    let mut layout: MonitorLayout = window
        .window()
        .with_winit_window(|w| {
            w.available_monitors()
                .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
                .collect()
        })
        .unwrap_or_default();
    layout.sort();
    layout
}

/// When a monitor wakes up, Windows may disconnect and reconnect it, or bring it back for a moment
/// at another resolution. Its cover window is then left elsewhere and the screen shows the desktop.
/// Whenever the monitors change, cover them all again.
fn follow_monitor_changes(window: &LockWindow, covers: &mut Vec<CoverWindow>, last: &mut Option<MonitorLayout>) {
    let layout = monitor_layout(window);
    match last {
        None => *last = Some(layout),
        Some(last) if *last == layout => {}
        Some(last) => {
            log!("[session] monitors changed: {last:?} -> {layout:?}");
            *last = layout;
            for cover in covers.drain(..) {
                let _ = cover.hide();
            }
            cover_secondary_monitors(window, covers);
            window.window().with_winit_window(|w| w.focus_window());
        }
    }
}

/// Puts the lock screen on the primary monitor and a `CoverWindow` on every other one.
fn cover_secondary_monitors(window: &LockWindow, covers: &mut Vec<CoverWindow>) {
    let secondary = window.window().with_winit_window(|w| {
        let primary = w.primary_monitor();
        w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(primary.clone())));
        w.available_monitors()
            .filter(|m| Some(m) != primary.as_ref())
            .collect::<Vec<_>>()
    });
    taskbar::mark_fullscreen(window.window());
    log!("[session] {} secondary monitor(s) to cover", secondary.as_ref().map_or(0, Vec::len));

    for monitor in secondary.unwrap_or_default() {
        match create_cover(&monitor, window) {
            Ok(cover) => covers.push(cover),
            Err(e) => log!("Could not cover monitor {:?}: {e}", monitor.name()),
        }
    }
}

fn create_cover(monitor: &winit::monitor::MonitorHandle, lock: &LockWindow) -> Result<CoverWindow, slint::PlatformError> {
    let cover = CoverWindow::new()?;
    cover.global::<L>().set_it(i18n::is_italian());
    cover.set_time_chars(lock.get_time_chars());
    // Start as dark as the lock screen currently is
    cover.set_shade_level(lock.get_shade_level());
    cover.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
    dpi::install(cover.window());

    // Open the window on its monitor, then make it full screen there
    let position = monitor.position();
    cover.window().set_position(slint::PhysicalPosition::new(position.x, position.y));
    cover.window().set_fullscreen(true);
    cover.show()?;
    cover.window().with_winit_window(|w| {
        w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(monitor.clone()))));
    });
    // Otherwise the taskbar of that monitor stays visible on top (see taskbar.rs)
    taskbar::mark_fullscreen(cover.window());
    Ok(cover)
}

/// Whenever the lock screen loses focus (a click on another monitor, Ctrl+Alt+Del → Task Manager…),
/// take it back right away, like the Deactivated handler of the C# version.
fn keep_focus(window: &LockWindow) {
    let weak = window.as_weak();
    window.window().on_winit_window_event(move |window, event| {
        if let EventResult::PreventDefault = dpi::follow_scale_factor(window, event) {
            return EventResult::PreventDefault;
        }
        if matches!(event, winit::event::WindowEvent::Focused(false)) && power::desktop_unlocked() {
            // (Not when Windows was just locked: focus_window presses a key, which would keep the
            // monitors on. The countdown tick takes the focus back once it's unlocked.)
            // Deferred to the next loop iteration, so Windows has finished switching windows
            let weak = weak.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(window) = weak.upgrade().filter(|w| !w.get_completed()) {
                    window.window().with_winit_window(|w| w.focus_window());
                }
            });
        }
        EventResult::Propagate
    });
}

/// Counts Ctrl+Shift+X presses; after three in a row the Emergency Exit button appears, if any
/// of the day's exits are left.
fn setup_emergency_exit(window: &LockWindow) {
    // (presses so far, time of the last press). Cell allows updating it from inside the callback.
    let presses = Cell::new((0u32, None::<Instant>));
    let weak = window.as_weak();
    window.on_emergency_key_pressed(move || {
        let Some(window) = weak.upgrade() else { return };
        let now = Instant::now();
        let (count, last) = presses.get();
        let count = match last {
            Some(t) if now - t < EMERGENCY_WINDOW => count + 1,
            _ => 1,
        };

        if count >= EMERGENCY_PRESSES {
            presses.set((0, None));
            let mut left = 0;
            crate::with_app(|app| left = crate::sharing::exits_left(app));
            if left == 0 {
                window.set_status_message(no_exits_left().into());
                return;
            }
            window.set_emergency_visible(true);
            let msg = if i18n::is_italian() {
                if left == 1 {
                    "Ultima uscita di emergenza rimasta oggi".to_string()
                } else {
                    format!("Uscite di emergenza rimaste oggi: {left} su {}", crate::sync::EXITS_PER_DAY)
                }
            } else {
                format!("Emergency exits left today: {left} of {}", crate::sync::EXITS_PER_DAY)
            };
            window.set_status_message(msg.into());
        } else {
            let left = EMERGENCY_PRESSES - count;
            let msg = if i18n::is_italian() {
                if left == 1 {
                    "Uscita di emergenza: premi Ctrl+Shift+X ancora 1 volta".to_string()
                } else {
                    format!("Uscita di emergenza: premi Ctrl+Shift+X ancora {left} volte")
                }
            } else {
                format!("Emergency exit: Press Ctrl+Shift+X {left} more time(s)")
            };
            window.set_status_message(msg.into());
            presses.set((count, Some(now)));
        }
    });
}

fn no_exits_left() -> String {
    let all = crate::sync::EXITS_PER_DAY;
    if i18n::is_italian() {
        format!("Uscite di emergenza finite per oggi: le {all} del giorno sono già state usate sui tuoi dispositivi")
    } else {
        format!("No emergency exits left today: all {all} have been used on your devices")
    }
}

/// Picks a message without pulling in a random-number crate: the clock's nanoseconds are random enough here
fn random_message() -> &'static str {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    let messages = if i18n::is_italian() { &MESSAGES_IT } else { &MESSAGES_EN };
    messages[nanos % messages.len()]
}
