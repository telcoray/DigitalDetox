//! Screen and power control during a detox: user idle time, switching the monitor off and on,
//! and keeping the PC from going to sleep (which would pause the countdown).

use std::time::Duration;

use slint::winit_030::{WinitWindowAccessor, winit};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES,
    SetThreadExecutionState,
};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW,
    WTSSessionInfoEx,
};
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MONITORPOWER, WM_SYSCOMMAND};
use windows::core::PWSTR;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// True on PCs with Modern Standby (most recent laptops). There, switching the monitor off is
/// treated like pressing the power button: the PC goes to standby and asks to sign in again.
pub fn has_modern_standby() -> bool {
    let mut capabilities = SYSTEM_POWER_CAPABILITIES::default();
    unsafe { GetPwrCapabilities(&mut capabilities) && capabilities.AoAc }
}

/// True on PCs with a built-in battery, i.e. laptops and tablets running Windows. A UPS counts
/// as a short-term battery, so a desktop plugged into one isn't taken for a laptop.
pub fn has_battery() -> bool {
    let mut capabilities = SYSTEM_POWER_CAPABILITIES::default();
    unsafe {
        GetPwrCapabilities(&mut capabilities)
            && capabilities.SystemBatteriesPresent
            && !capabilities.BatteriesAreShortTerm
    }
}

/// How long since the last key press or mouse movement, anywhere in the system
pub fn idle_time() -> Duration {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            // Both are milliseconds since boot; wrapping_sub copes with the counter rolling over
            Duration::from_millis(GetTickCount().wrapping_sub(info.dwTime) as u64)
        } else {
            Duration::ZERO
        }
    }
}

/// True from Win+L until the user has signed in again. None if Windows doesn't say.
fn session_locked() -> Option<bool> {
    let mut buffer = PWSTR::null();
    let mut size = 0;
    unsafe {
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut size).ok()?;
        let complete = !buffer.is_null() && size as usize >= size_of::<WTSINFOEXW>();
        let info = complete.then(|| (buffer.0 as *const WTSINFOEXW).read_unaligned());
        WTSFreeMemory(buffer.0 as *mut _);
        let info = info.filter(|info| info.Level == 1)?;
        Some(info.Data.WTSInfoExLevel1.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK)
    }
}

/// Milliseconds since Windows started, sleep included. Setting the clock doesn't change it.
pub fn uptime_ms() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// False while Windows is locked, or shows a screen of its own such as Ctrl+Alt+Del or a UAC
/// prompt: then the desktop that receives the input belongs to the system, and this app can't
/// open it. That alone isn't enough: Windows 11 shows the first page of its lock screen (the
/// clock) on the user's own desktop, which can still be opened.
pub fn desktop_unlocked() -> bool {
    if session_locked() == Some(true) {
        return false;
    }
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                true
            }
            Err(_) => false,
        }
    }
}

/// Switches the monitors off, like Windows does after a few idle minutes.
/// Any mouse movement or key press switches them back on (Windows handles that by itself).
pub fn turn_monitors_off(window: &slint::Window) {
    let Some(hwnd) = window.with_winit_window(hwnd_of).flatten() else {
        return log!("[power] can't switch the monitors off: no native window");
    };
    // 2 = power off. Posted rather than sent, so we never wait on the system to handle it.
    match unsafe { PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)) } {
        Ok(()) => log!("[power] monitors off requested"),
        Err(e) => log!("[power] can't switch the monitors off: {e}"),
    }
}

/// Switches the monitors back on, e.g. to show "Detox Complete!" at the end.
/// Does nothing while Windows is on its lock/sign-in screen so a standby PC or laptop stays dark.
pub fn wake_monitors() {
    if !desktop_unlocked() {
        log!("[power] desktop is locked, not waking monitors");
        return;
    }
    unsafe {
        // Tells Windows the display is needed right now
        SetThreadExecutionState(ES_DISPLAY_REQUIRED);
        // A zero-distance mouse movement counts as user input, which is what reliably
        // turns a monitor back on (the cursor doesn't actually move)
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } },
        };
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// While active, the PC doesn't go to sleep (the display is still allowed to turn off).
/// Paused automatically while Windows is on its lock screen so the PC can still enter standby.
pub struct KeepSystemAwake {
    active: bool,
}

impl KeepSystemAwake {
    pub fn new(active: bool) -> Self {
        let mut guard = Self { active: false };
        guard.set_active(active);
        guard
    }

    pub fn set_active(&mut self, active: bool) {
        if self.active == active {
            return;
        }
        self.active = active;
        unsafe {
            let flags = if active { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
            SetThreadExecutionState(flags);
        }
    }
}

impl Drop for KeepSystemAwake {
    fn drop(&mut self) {
        // Back to normal: the PC may sleep again according to the user's power settings
        self.set_active(false);
    }
}

pub(crate) fn hwnd_of(window: &winit::window::Window) -> Option<HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_says_whether_the_session_is_locked() {
        assert!(super::session_locked().is_some());
    }
}
