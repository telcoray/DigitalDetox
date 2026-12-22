//! The reminder a minute before a Pomodoro break: a small card in the bottom-right corner of the
//! primary monitor, just above the taskbar. It must not take the focus away from whatever you're
//! typing in. The same card, with two buttons, asks before the Pomodoro starts by itself.

use std::time::Duration;

use slint::winit_030::winit::platform::windows::WindowExtWindows;
use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{ComponentHandle, Timer};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, SPI_GETWORKAREA, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::power::hwnd_of;
use crate::{L, ReminderWindow, i18n};

/// Same sizes as in reminder.slint, in logical pixels: width, and height without and with buttons
const SIZE: (f32, f32) = (340.0, 88.0);
const HEIGHT_WITH_BUTTONS: f32 = 132.0;
/// Distance from the edges of the screen (and from the taskbar), in logical pixels
const MARGIN: f32 = 12.0;
/// How often, and how many times, to check whether the native window exists yet (2 s in all)
const CREATION_RETRY: Duration = Duration::from_millis(10);
const CREATION_TRIES: u32 = 200;

/// Visual accent of the card: Pomodoro red or Detox/Schedule blue
#[derive(Clone, Copy)]
pub enum Tone {
    Pomodoro,
    Detox,
}

/// The card disappears when this is dropped
pub struct Reminder(ReminderWindow);

impl Reminder {
    /// The break reminder: clicking it closes it
    pub fn show(message: &str, badge: &str) -> Result<Self, slint::PlatformError> {
        let window = ReminderWindow::new()?;
        window.global::<L>().set_it(i18n::is_italian());
        window.set_badge(badge.into());
        window.set_message(message.into());
        let weak = window.as_weak();
        window.on_dismissed(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });
        Self::place(window, SIZE.1)
    }

    /// A question with two buttons. The card stays until this value is dropped.
    pub fn ask(
        tone: Tone,
        heading: &str,
        badge: &str,
        message: &str,
        (action, on_action): (&str, impl Fn() + 'static),
        (cancel, on_cancel): (&str, impl Fn() + 'static),
    ) -> Result<Self, slint::PlatformError> {
        let window = ReminderWindow::new()?;
        window.global::<L>().set_it(i18n::is_italian());
        window.set_pomodoro(matches!(tone, Tone::Pomodoro));
        window.set_heading(heading.into());
        window.set_badge(badge.into());
        window.set_message(message.into());
        window.set_action_text(action.into());
        window.set_cancel_text(cancel.into());
        window.on_action(on_action);
        window.on_cancelled(on_cancel);
        Self::place(window, HEIGHT_WITH_BUTTONS)
    }

    pub fn set_message(&self, message: &str) {
        self.0.set_message(message.into());
    }

    /// Shows the card in the corner, without taking the focus
    fn place(window: ReminderWindow, height: f32) -> Result<Self, slint::PlatformError> {
        crate::dpi::install(window.window());
        // Only the card goes: a countdown keeps going, and what it leads to still happens
        let weak = window.as_weak();
        window.on_hide_clicked(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });

        let previous = unsafe { GetForegroundWindow() };
        // A first guess, so the window is created on the primary monitor and not elsewhere
        if let Some(area) = work_area() {
            let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
            let x = area.right - ((SIZE.0 + MARGIN) * scale).round() as i32;
            let y = area.bottom - ((height + MARGIN) * scale).round() as i32;
            window.window().set_position(slint::PhysicalPosition::new(x, y));
        }
        window.show()?;
        set_up_when_created(window.as_weak(), previous, CREATION_TRIES);
        Ok(Self(window))
    }
}

/// Slint only creates the native window on the next turn of the event loop, so right after
/// `show` there is nothing to set up yet: try again shortly until it exists.
fn set_up_when_created(weak: slint::Weak<ReminderWindow>, previous: HWND, tries: u32) {
    // Gone if the card was closed in the meantime
    let Some(window) = weak.upgrade() else { return };
    if window.window().with_winit_window(|w| set_up(w, previous)).is_none() {
        if tries == 0 {
            log!("[pomodoro] the card's window was never created");
            return;
        }
        Timer::single_shot(CREATION_RETRY, move || set_up_when_created(weak, previous, tries - 1));
        return;
    }
    // The window may still be resized for the monitor's scale right after it appears:
    // place it again once that has happened
    Timer::single_shot(Duration::from_millis(200), move || {
        if let Some(window) = weak.upgrade() {
            window.window().with_winit_window(|w| hwnd_of(w).map(move_to_corner));
        }
    });
}

/// Takes the card off the taskbar, stops it from taking the focus and puts it in the corner
fn set_up(w: &winit::window::Window, previous: HWND) {
    w.set_skip_taskbar(true);
    let Some(hwnd) = hwnd_of(w) else { return };
    unsafe {
        // No taskbar button (WS_EX_APPWINDOW would override WS_EX_TOOLWINDOW if left set),
        // and clicking it doesn't make it the active window.
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style = (style & !(WS_EX_APPWINDOW.0 as isize)) | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize;
        // Hidden while the styles change: the taskbar only looks at them when a window is shown
        let _ = ShowWindow(hwnd, SW_HIDE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        // If showing it took the focus anyway, give it back
        if GetForegroundWindow() == hwnd && !previous.is_invalid() {
            let _ = SetForegroundWindow(previous);
        }
    }
    move_to_corner(hwnd);
}

impl Drop for Reminder {
    fn drop(&mut self) {
        let _ = self.0.hide();
    }
}

/// The primary monitor minus the taskbar, in physical pixels
fn work_area() -> Option<RECT> {
    let mut area = RECT::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    }
    .ok()
    .map(|()| area)
}

/// Bottom-right corner of the work area, using the window's actual size in pixels
fn move_to_corner(hwnd: HWND) {
    let Some(area) = work_area() else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return;
    }
    let margin = (MARGIN * unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0).round() as i32;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let (x, y) = (area.right - width - margin, area.bottom - height - margin);
    log!(
        "[pomodoro] reminder {width}x{height} at {x},{y} (work area {},{} - {},{})",
        area.left, area.top, area.right, area.bottom
    );
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
