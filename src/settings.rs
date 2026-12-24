//! The app's own preferences, in %LOCALAPPDATA%\DigitalDetox\settings.json. "Start with
//! Windows" lives in the registry instead (see autostart.rs), and syncing in sync.json.

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Start the Pomodoro by itself on the first use of the PC each day (see auto_pomodoro.rs)
    #[serde(default)]
    pub auto_pomodoro: bool,
    /// The last day it was offered or already running, as "2026-11-19"
    #[serde(default)]
    pub auto_pomodoro_day: String,
    /// The lengths and rounds of a Pomodoro started here (see pomodoro.rs)
    #[serde(default)]
    pub pomodoro: crate::sync::Plan,
    /// Offer a break after a long stretch at the PC (see break_reminder.rs)
    #[serde(default)]
    pub break_reminder: bool,
    /// Detoxes at set times each day, in time order (see schedule.rs)
    #[serde(default)]
    pub schedule: Vec<Appointment>,
    /// The recent emergency exits, here and on paired devices: only a few a day (see sharing.rs)
    #[serde(default)]
    pub emergency_exits: Vec<crate::sync::Exit>,
    /// Release notes saved right before an in-app update, shown once after restarting on the new version
    #[serde(default)]
    pub changelog_version: String,
    #[serde(default)]
    pub changelog_notes: String,
}

/// A detox at a set time on some days of the week: at 13:00 for 30 minutes, Monday to Friday
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Appointment {
    pub hour: u32,
    pub minute: u32,
    pub minutes: u32,
    /// One bit per day, Monday first (bit 0) to Sunday (bit 6). Set times saved before days
    /// existed are for every day.
    #[serde(default = "every_day")]
    pub days: u8,
}

pub const EVERY_DAY: u8 = 0b111_1111;

fn every_day() -> u8 {
    EVERY_DAY
}

impl Settings {
    pub fn load() -> Self {
        match std::fs::read(path()) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let settings = Self::new_install();
                // Saved now, or every start until the first change would count as the first day
                settings.save();
                settings
            }
            Err(_) => Self::default(),
        }
    }

    /// Nothing saved yet. The 90-minute break and the daily Pomodoro are on from the start only
    /// here: settings saved by an earlier version keep what they had. The Pomodoro begins
    /// tomorrow, not right after installing.
    fn new_install() -> Self {
        Self {
            break_reminder: true,
            auto_pomodoro: true,
            auto_pomodoro_day: crate::auto_pomodoro::today(),
            ..Self::default()
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(crate::log::data_dir());
        if let Ok(json) = serde_json::to_vec_pretty(self)
            && let Err(e) = std::fs::write(path(), json)
        {
            log!("[settings] couldn't save the settings: {e}");
        }
    }
}

fn path() -> std::path::PathBuf {
    crate::log::data_dir().join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_reminder_and_daily_pomodoro_are_on_for_new_installs_only() {
        let new = Settings::new_install();
        assert!(new.break_reminder && new.auto_pomodoro);
        // Not on the day it was installed
        assert_eq!(new.auto_pomodoro_day, crate::auto_pomodoro::today());
        // Saved before the option existed, or with it off
        for saved in ["{}", r#"{"break_reminder": false, "auto_pomodoro": false}"#] {
            let settings = serde_json::from_str::<Settings>(saved).unwrap();
            assert!(!settings.break_reminder && !settings.auto_pomodoro);
        }
        // The new default survives being saved
        let json = serde_json::to_string(&Settings::new_install()).unwrap();
        let settings = serde_json::from_str::<Settings>(&json).unwrap();
        assert!(settings.break_reminder && settings.auto_pomodoro);
    }
}
