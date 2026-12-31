# Notes

Shared working notes for the agents on this project. Update at the end of each session; keep it short.

_Last updated: 2026-12-31_

## Current state

- Latest release: **v2.17.1** (2026-12-31), published on GitHub with installer, zip and signed APK.
  Not sent to winget. Published without a test on real devices: only the paused Pomodoro change below.
- **v2.17.0** (2026-12-29), not sent to winget either. Published without a reported test on real devices; still to try: the 45-minute
  break, the navigation app and the "off and on again" banner on Android, and the scrolling What's
  new card on Windows (updating with the app's Update button).
- Break reminder with paused Pomodoro (`src/break_reminder.rs`, `DetoxService.java`): a paused
  Pomodoro no longer suppresses the 90-minute (Windows) / 45-minute (Android) break reminder; only
  an active (unpaused) Pomodoro or an active lock suppresses it. Not yet tested on real devices.
  On Android accepting that break lost the paused Pomodoro (found reading the code, 2026-12-31): now
  it's kept and put back, still paused, after the lock or an emergency exit, unless a paired device
  changed it meanwhile (`SetAside.java`). Covered by `SetAsideTest`, not tested on a device. Someone
  else's detox still replaces it on Android. Both since 2.17.1.
- **v2.16.0** (2026-12-24), published on GitHub with installer, zip and signed APK.
  Sent to winget (see below). Tested by the user before publishing:
  pairing on the PC and laptop, the optional 2-hour window on the phone. Not tested on real devices:
  the daily Pomodoro in a new Windows install, a laptop that sleeps while another device is in use.
  What's in it (user's requests):
  - "Start on its own each day" is on by default in new Windows installs, from the day after
    installing (`Settings::new_install`); updates keep what they had. Android stays off by default.
    The PC's daily Pomodoro still starts on paired phones too (choice of 2026-11-20).
  - A Pomodoro's focus time runs while at least one of your own devices is in use, wherever it was
    started (user's request: a PC or laptop in use keeps the phone's going; with Win+L and the
    phone locked it must stop). With none it pauses, and the first device used again resumes it;
    breaks aren't paused. "In use": Windows not locked (5 s grace), phone unlocked with the screen on.
    `pomodoro::lock_action`, `AwayPause.java`, `DetoxService.checkAway`. Replaces 2.15.2's rule
    (only the PC that started it paused, whatever the phone was doing).
  - Android: the 2-hour window without emergency exit is optional, no longer asked before the first
    detox or Pomodoro, and can be turned off (not during the window or a lock).
  - Protocol: State carries `in_use`, a Pomodoro `away` (paused by itself). Both optional; **all
    devices need the update** for this. Automatic changes raise the version by 1 (Android) or 2
    (Windows), so anything done by hand meanwhile wins.
  - A sleeping phone can miss the PC's pause: on unlock it asks for up to 10 s before starting a
    break (`catchUp`); if nobody answers, it goes on from when a device was last in use.
  - Tested by the user on the phone and PC (2026-12-24), Pomodoro started on the phone: stops with
    both locked, whichever is locked first, resumes from either, goes on while the PC is in use.
    Started on the PC, everything locked, then the phone unlocked: goes on from where it was.
  - A PC that goes to sleep by itself isn't locked first, and the app stands still: the time went on
    (found by the user on the laptop, 2026-12-24). Now a gap of 10 s between checks counts as sleep
    and pauses from when it began (`LockPause::slept`, `Tracker::pause_since`). If another device
    was in use, it waits up to 10 s to hear from it first. Tested by the user on the
    laptop (2026-12-24), also when it sleeps past the time of the break.
- Personal Mode sync roles & suggest/enforce detox over LAN (Phase 1, Windows & Android,
  `src/sync/protocol.rs`, `src/sync/mod.rs`, `src/sync/config.rs`, `src/sharing.rs`,
  `ui/main_window.slint`, `android/native/src/lib.rs`, `DetoxService.java`, `MainActivity.java`):
  - Pairing supports 4 roles (`own`, `partner`, `child` ↔ `parent`, `friend`), backwards-compatible
    with older versions (`role` optional in `PairReply`, defaults to `own`).
  - **Since 2.15.1:** your own devices share one group key; anyone else's device
    is a `Link` with its own key (`protocol::Link`; Windows: `Peer::link_*` in sync.json, Android:
    `Links.java`, in the Vault). In 2.15.0 everyone got the group key, so your other devices took a
    friend's device for yours: their detox locked everything and used up your emergency exits.
    A device that had paired someone else with 2.15.0 leaves its group at the first start and asks
    to pair again (`Config::drop_shared_group`, `Links.sharedGroup`).
    Whoever paired other people with 2.15.0 must update and pair again **all** devices (it's in
    the release notes).
  - A link carries only the status the role may see (`friend` is sent Idle), never versions or exits.
    Pairing with someone else no longer leaves your own group. A parent sees an enforced detox.
  - `Message::Request` goes only over a link, is checked in the worker (role, `sent_at` within
    2 minutes of this device's clock, repeated ids), and is refused from 2.15.0 (no `sent_at`).
  - Windows: a Pomodoro interrupted by someone else's detox comes back after the lock. Android
    doesn't resume it (as with any phone-only detox).
  - Packets are signed, not encrypted: someone recording the network could read the status.
  - Covered by worker tests (`src/sync/mod.rs`) and `LinksTest`. Tested by the user on the PC, laptop
    and phone (2026-12-21): own devices stay paired and lock together, a friend's detox locks nobody
    else, suggest, enforce with "in detox" shown to the parent, pairing the phone as own again.
    The Partner role works too. Not tested: the forced new pairing after 2.15.0 roles.
- Nicknames for paired devices (user's idea, since 2.15.1, Windows and Android): click or tap a
  device's name in the Sync list. Kept by device id on this device only and never sent
  (`Config::nicknames` in sync.json; the "session" prefs on Android), so they survive pairing again
  but not unpairing or reinstalling the other device. The list is ordered own, partner,
  parent/child, friend (user's choice). Tested by the user on the PC and phone (2026-12-21).
- Post-update "What's new" changelog with `✓` dismiss (Windows & Android, `src/updater.rs`,
  `src/settings.rs`, `src/main.rs`, `ui/main_window.slint`, `Updater.java`, `MainActivity.java`):
  when clicking Update, saves the GitHub release notes (formatted as clean plain bullets) locally;
  on the first launch of the new version, shows a compact "What's new in vX.Y.Z" card with a `✓`
  button that permanently dismisses it until the next update. Covered by unit tests on both
  platforms, and tested by the user with a real update.
  On Windows, notes longer than the window ran out of the card (found by the user, 2026-12-24, with
  2.16.0's): since 2.17.0 the text scrolls; checked in a rendered image with
  2.16.0's notes, not in the app.
- (Rule changed after 2.15.2, see the top.) Windows auto-pause/resume Pomodoro on lock screen (`pomodoro::LockPause`,
  `sharing::is_local_author`, `src/main.rs`): when this PC/laptop is leading an active Pomodoro
  (started or resumed here) and Windows stays on its lock/sign-in screen
  (`!power::desktop_unlocked()`, e.g. `Win+L` / keyboard lock button) for 5 seconds outside a break
  lock, the Pomodoro pauses automatically and publishes the pause to paired devices; when Windows
  is unlocked again, it resumes automatically (manual pauses stay paused). Brief UAC prompts (<5 s)
  don't trigger it, and a second locked PC following a remote Pomodoro won't pause it. Covered by 4
  unit tests. It never worked up to 2.15.1: `power::desktop_unlocked` only tried to open the input
  desktop, which still succeeds with Windows 11's lock screen up. **Since 2.15.2:**
  it also asks Windows for the session's state (`power::session_locked`). Tested by the
  user on the PC (2026-12-21): pauses about 5 s after Win+L, resumes on unlock.
- Android Wi-Fi drop for remote Pomodoro (`WifiDropPolicy.java`, `DetoxService.java`): when a
  phone/tablet is following a Pomodoro started on another device (`!local && !device.equals(author)`)
  and loses its Wi-Fi connection while Wi-Fi is still enabled in Settings (`isWifiEnabled()`, so
  toggling Wi-Fi off or airplane mode can't be used as a bypass) for 60 s, it stops following it
  locally (`shared = idle`, `version = 0`) without stopping the PC's Pomodoro and without
  interrupting an active lock; re-syncs automatically when returning to the Wi-Fi. Covered by
  `WifiDropPolicyTest`; tested by the user on the phone.
- Manual local-only detox option (Windows & Android, `ui/main_window.slint`, `src/sharing.rs`,
  `src/main.rs`, `DetoxService.java`, `MainActivity.java`): when Sync is enabled and at least one
  paired device is online, the Detox tab shows an "Only on this device" switch (off by default) so
  a manual detox can lock only the current device without syncing to paired peers. Tested by the
  user.
- Android "Break after 45 minutes" (Schedule tab, `BreakReminder.java`, `DetoxService.java`,
  `MainActivity.java`): after 45 min of continuous phone use (reset by 5 min with screen
  off/locked), shows a notification offering a 10-minute break on this phone only
  (`publishLocal`), with "Take a break" / "Later" (snooze 15 min). Covered by `BreakReminderTest`;
  the notice, "Later" (back after 15 min) and the 10-minute lock work on the user's tablet
  (2026-12-22). **Since 2.15.2:** on by default for new
  installs only (user's choice, 2026-12-22), on Android (`firstInstallTime == lastUpdateTime`,
  decided once and saved) and Windows (`Settings::new_install`, when there's no settings.json).
  **Since 2.17.0, not tested on a device:** on Android a navigation app in front (fixed list in
  `BreakReminder.NAVIGATION_APPS`, read from the accessibility service, `BlockService.app`) counts as
  a pause, with 5 min of grace after leaving it (user's report, 2026-12-26: asked for a break while
  driving with Maps). Navigation in a small floating window isn't recognised after the grace.
  **Also since 2.17.0:** 45 min on phones and tablets instead of 90 (user's choice, 2026-12-29);
  Windows stays at 90. The time is fixed, so updated apps change too; only on/off is a setting.
  Updates keep on/off as it was. On the user's tablet it went unseen because notifications were off.
- Android asks for notifications once, the first time the app is opened, also after an update
  (`MainActivity.askForNotificationsOnce`; since 2.15.2, user's choice,
  2026-12-22). Before, only Settings → Notifications asked, so on Android 13+ the notices could
  stay off unnoticed. Tested in the emulator: appears on a new install, allowing and refusing work,
  and it doesn't come back.
- Android status notification (user's request, 2026-12-22; since 2.15.2): with
  nothing going on it can be swiped away (Android 13+) and stays away, because it's posted only when
  its text changes (`DetoxService.showStatus`); a detox or a Pomodoro brings it back with the
  countdown. Android requires it for the foreground service. Tested by the user on a real device
  (2026-12-22): it stays away, and is back and can be swiped away again after a detox from the PC.
- GitHub Pages landing page (`docs/`): static HTML/CSS/JS showcase with IT/EN auto-detection +
  toggle, live Buteyko breathing preview, interactive screenshot switcher, and automatic latest
  release download links via the GitHub API. Ready to enable under GitHub Settings → Pages
  (`main` / `/docs`).
- Windows lock-screen / standby respect during Pomodoro and detox (`src/power.rs`, `src/session.rs`,
  `src/main.rs`): `power::wake_monitors()` now skips waking displays when Windows is on its
  lock/sign-in screen (`!desktop_unlocked()`), `KeepSystemAwake` pauses `ES_SYSTEM_REQUIRED` while
  locked so PCs/laptops can enter standby normally, and WMI brightness lowering / corner reminders
  are skipped while locked. **Up to 2.15.1** it relied on the same broken
  check, and opening the lock screen woke the monitors by itself (winit presses Alt to bring a
  full-screen window to the front). Since 2.15.2 a session that starts while Windows is locked only counts
  the time, and its lock screen opens on unlock (`session::present`). Never call `focus_window` or
  `SendInput` while locked. Tested by the user on the PC (2026-12-21): monitors stay off when a
  break starts, both covered on unlock; a break that ends while still locked keeps them off and
  shows no lock screen on unlock (2026-12-22). On the laptop (sleep after 3 min, locked, detox from
  the PC) it entered modern standby during the detox (event 506 in the System log), and the lock
  screen came back with the time left on waking it.
- In-app GitHub Releases updater on Windows and Android (`src/updater.rs`, `Updater.java`):
  - Windows: checks `/releases/latest` via WinHTTP (10 s after startup, then every 12 h); shows an
    update banner in `MainWindow` and an item in the tray menu. Clicking Update downloads the Inno
    Setup `.exe` and runs `/VERYSILENT /CLOSEAPPLICATIONS /NORESTART` (closes, upgrades, relaunches),
    or downloads the portable `.zip` and replaces the `.exe` via a hidden PowerShell helper.
  - Android: checks `/releases/latest` via `HttpURLConnection`, shows a banner across all tabs,
    and streams the signed APK into `PackageInstaller` (prompting Android's native Update dialog).
  - Both accept only HTTPS downloads from `github.com` / `*.githubusercontent.com`. Tested by
    the user with a real release, on Windows and Android.
- Italian UI on Windows and Android (after 2.10.0, tested by the user on both):
  - Windows (`src/i18n.rs`, Slint `global L`): follows Windows' display language automatically via
    `GetUserDefaultUILanguage()` (works both after the installer and in the portable zip). Italian
    on Italian Windows, English otherwise. Covers main window, lock screen, secondary monitor cover,
    corner reminder cards, calming messages and tray menu.
  - Android (`res/values/strings.xml` and `res/values-it/strings.xml`): all UI, dialog, lock
    screen and notification strings moved to Android string resources, so Android automatically
    picks Italian or English based on the device's system language.
- Pomodoro presets (`15 / 3`, `25 / 5`, `50 / 10` with 9 / 15 / 30 min long break, 4 rounds, no
  total limit) inside "Change times" on both Windows and Android (fills the fields, saved with
  Save). Not yet tested on real devices, except that the PC and laptop follow times changed on the
  phone (user, 2026-12-22).
- Android Wi-Fi network change detection (`DetoxService.watchNetwork`, native `"addresses"` op,
  `Sync::refresh_network`): updates broadcast addresses and re-announces immediately when Wi-Fi
  connects, disconnects or changes IP. User tested (2026-12-22): with Wi-Fi off the phone shows
  offline after about 10 s, as intended, and comes back online by itself.
- Android countdown notifications (`daily` channel): explicit vibration, `CATEGORY_REMINDER` and
  `VISIBILITY_PUBLIC` (keeping `session` silent); Settings → Notifications now opens Android's
  notification channel settings once `POST_NOTIFICATIONS` is granted (helpful on Honor to enable
  banners). Not yet tested on real devices.
- Android CI job added to `.github/workflows/ci.yml`: builds `assembleDebug`, runs
  `testDebugUnitTest` and `lintDebug`, plus `cargo test` and `cargo clippy -D warnings` on
  `android/native`.
- Corner reminder card (`ui/reminder.slint`, `src/reminder.rs`): added a tomato-red duration badge
  (e.g. `15 min`, `5 min`) next to the heading (confirmed by the user, 2026-12-22). **Since 2.15.2:**
  the card no longer has a taskbar button nor takes the focus. Slint creates the
  native window only on the next turn of the event loop, so `with_winit_window` right after `show`
  silently does nothing; the card now waits for it (`reminder::set_up_when_created`). Tested by the
  user (2026-12-22): no taskbar button, and typing goes on undisturbed when the card appears.
- Android blocking-off warning banner (`MainActivity.java`): shown right below the tab bar on all
  four tabs whenever the Accessibility service isn't running, with a quick "Set up blocking" button.
  Tested by the user on the phone (2026-12-22).
- Android, after a phone restart (user's report, HONOR, 2026-12-26): the banner said blocking was off
  while Android's switch was on. The switch being on doesn't mean Android started the service; an app
  can't start it itself. Turning the switch off and on fixed it, and after
  allowing all three options in HONOR's App launch settings it survived a restart (user,
  2026-12-26, one restart, on the released app): so most likely HONOR's automatic management.
  Since 2.17.0, not tested: `BlockService.onDestroy`
  no longer clears a newer instance, and the banner and guide now say "off and on again" when the
  switch is on but the service isn't running (`switchedOn`).
- Android emergency exit friction & escape-hatch hardening (`EmergencyPolicy.java`, `BlockService.java`,
  `DetoxService.java`, `MainActivity.java`): emergency exit is hidden behind 5 taps on the lock-screen
  countdown timer, requires a continuous 30-second hold (progress bar) followed by a 5-second
  confirmation tap, and counts toward the shared daily limit below. Users can choose
  (required up to 2.15.2, optional and off by default since) a 2-hour consecutive strict window between 08:00 and 18:00 during which emergency exit is completely
  disabled (cannot be changed while locked or inside the active window). Also collapses the
  notification shade (`GLOBAL_ACTION_DISMISS_NOTIFICATION_SHADE` on API 31+), sends Settings /
  OEM app manager / package installer back to Home during a lock, and restarts `DetoxService` from
  `BlockService.onServiceConnected()` after boot if a lock is still active. Tested by the user on the phone.
- Emergency exits limited to **7 a day across all paired devices** (user's choice, 2026-12-14;
  day starts at 5:00). Every State message carries the recent exits each device knows of
  (`exits`, optional; older versions ignore it and don't relay it), merged by
  `protocol::merge_exits` (kept 48 h, at most 32). Windows saves them in settings.json
  (`emergency_exits`), Android in the "session" prefs (`exits`, merged through the native
  `merge_exits` op). With Sync off only this device's exits count. Two devices exiting at the same
  moment while out of touch can go past 7. Windows: after the 3rd Ctrl+Shift+X the status line
  says how many are left, or that none are (no button). Android: replaces 2.11.0's phone-only
  limit of 5 (the old `exit_count` in the "emergency" prefs is no longer read);
  `EmergencyPolicy.remainingToday` reads the shared list, the strict window and the morning
  no-exit lock still apply. The shared limit was tested by the user.
- v2.8.1 and v2.8.2 fixed the lock screen when monitors wake up or are reconnected during a lock:
  the lock re-covers every monitor (checked 4 times a second, logged as `[session] monitors changed`)
  and taskbars are looked up again each time, so ones Windows recreates are hidden and restored too.
  Tested by the user, monitor switched off and on during a detox: works.

- v2.8.3: the installer offers an optional "Start with Windows" checkbox (English/Italian), using the
  same per-user Run entry and `--background` as the tray menu; upgrades start from the current
  setting. Tested by the user.
- "Start on its own each day" (Pomodoro tab, saved in settings.json): on the first
  use of each day (day starts at 5:00; input in the last minute, past the Windows lock screen) a
  corner card counts down 30 s, then starts a Pomodoro. User tested the card and the automatic
  start. After 2.9.0 (user's choice, 2026-11-20) it's shared like any Pomodoro: the PC's or
  laptop's daily Pomodoro starts on every paired device, while the phone's stays on the phone.
  So every Pomodoro on Windows is shared now (`PomodoroRun::shared` was removed). A Pomodoro left
  paused since an earlier day (e.g. paused on the phone at 1:25) no longer blocks it: today's
  replaces it. Both not yet tested.
- Android: after "Set up blocking", a step-by-step guide for apps installed from a file (Android
  13+ "restricted settings": tap the grey switch, App info → ⋮ → Allow restricted settings).
  After 2.9.0; not yet tested. A signed APK without a release: run the Release workflow by hand,
  download the `android-files` artifact.
- Android Pomodoro tab (after 2.9.0, not yet tested): "Change times" (same plan and limits as
  Windows, saved in the "pomodoro" prefs, sent with a Pomodoro started on the phone) and "Start
  on its own each day" with a "From" time (user's idea, default 08:00: phone use in the morning
  before school/work doesn't count). The first unlock after that time shows a notification
  counting down 30 s ("Start now" / "Not today"), then a Pomodoro starts on the phone only
  (`DetoxService.local`: kept out of sync, like Windows' unshared daily Pomodoro). Windows keeps
  its fixed 5:00 day start: the user doesn't want the "From" time on the PC.
  User tested: custom times from the phone are followed by the PC; the daily start works (the
  notification wasn't noticed: Honor shows new channels without a banner).
- Device icons in the Sync list (2026-11-23, Windows and Android): every State message carries
  an optional `form` (desktop / laptop / tablet / phone; unknown values read as `Other`, older
  versions leave it out and ignore it). Windows: laptop if `GetPwrCapabilities` reports a
  battery that isn't short-term (a UPS is), else desktop. Android: tablet if the smallest
  screen width is ≥ 600 dp. Kept in sync.json (`Peer::form`); Android keeps it in memory.
  Icons: assets/devices/*.svg and res/drawable/device_*.xml (same paths). Not yet tested on
  the real devices.
- Android "Wait in the morning" (Detox tab, user's idea 2026-11-22, MorningLock.java): enabled by
  default (starts from the next morning on fresh install/update, still toggleable). The first
  unlock of each day (day starts at 05:00, like Windows) locks the phone right away for
  15/30/45/60 min, on this phone only (`publishLocal`); 15- and 30-minute morning locks have no
  emergency exit (`no_exit: true`). It doesn't interrupt a running Pomodoro, but replaces one left
  paused since before 05:00. The daily Pomodoro and set times wait until it's over. Tested in the
  emulator and by the user on the phone.
- Android lock screen (BlockService) redesigned like Windows': breathing guide (2/3/4 s, blue
  circle between two rings), light countdown, "Unlocks at", one of Windows' calm messages,
  "Pomodoro break" as title during a break, quiet outlined emergency buttons at the bottom.
- Android "Change times" is a panel on the Pomodoro page (no dialog); all dialogs use the app's
  dark colours (themes.xml).
- Android time pickers (Schedule's "Add a time", Pomodoro's "From") are two vertical wheels
  (NumberPicker, hours and minutes) inside the dialog, at the user's request (2026-11-21).
- Testing Android on the PC: the SDK has the AVD `Medium_Phone_API_36.1` (x86_64; it runs the
  arm64 native library through ARM translation). Start it with
  `C:\Android\emulator\emulator.exe -avd Medium_Phone_API_36.1`, then
  `adb install -r app\build\outputs\apk\debug\app-debug.apk`. Its Sync can't reach the LAN.
- Android, after that (not yet tested): days of the week for the daily Pomodoro, and a Schedule
  tab like Windows' (up to 4 set times with days, notification a minute before with Start now /
  Skip, then a detox on this phone only, `publishLocal`; skipped during a Pomodoro). Set times
  tested by the user on the phone (2026-12-22); the days for the daily Pomodoro not yet.
- New Schedule tab (tabs are now 0 Detox, 1 Pomodoro, 2 Schedule, 3 Sync), since 2.9.0:
  - set times (schedule.rs): up to 4 detoxes, e.g. 13:00 for 30 min, each on chosen weekdays
    (bitmask in settings.json, Monday = bit 0; older entries default to every day); a corner card counts
    down the last minute ("Start now" / "Skip"), then locks. This PC only, skipped during a
    Pomodoro or while Windows is locked, not fired after sleeping through it (> 2 min late).
  - "Break after 90 minutes" (break_reminder.rs, on by default for new installs since 2.15.2): after 90 min of use (5 min
    without input, sleep, a lock or a Pomodoro reset it) a card offers a 10-minute break
    ("Take a break" / "Later" = again in 15 min). This PC only.
  - User's choices (2026-11-19): 90 → 10 min, 1-minute warning then lock, this PC only, own tab.
  - Only one corner card at a time (`card_shown` in main.rs); a set time pushes the others away.
  - Tested by the user: set times (with Start now, Skip, Edit, days) and the card's hide arrow.
- Pomodoro plan ("Change times" in the Pomodoro tab, plan_editor.rs; saved as `pomodoro` in
  settings.json), since 2.9.0: focus / short / long break minutes, rounds before the long
  break, and total rounds (0 = until stopped; after the last round's break it stops and publishes
  Idle). User's choice: the plan travels with the shared Pomodoro (`plan` field in
  `Shared::Pomodoro`, serde default = 25/5/15 × 4, so older versions interoperate but ignore it).
  Android reads it in Session.java, keeps it on pause/resume, goes idle when done; it can't edit
  a plan yet (always starts 25/5/15 × 4). User tested a 1/1/2-minute, 3-round plan on the PC (it
  stops by itself) and "Back to the usual"; not yet tested on the phone or with a paired PC.
- Sync with four devices (PC, laptop, phone, tablet, using the debug APK on both Android
  devices) tested by the user: a 1-minute lock reached all four. A reinstalled device comes back
  with a new id. The Sync list now drops entries with the same name that aren't online
  (`Config::remember_peer`), so the old one doesn't stay "offline" forever. User confirmed this.
  A custom Pomodoro plan started on the PC was followed by all four.
- Clock correction (src/sync/clock.rs): the tablet's countdown was 4–5 s ahead even with
  automatic time on. Every State message now carries `sent_at` (the sender's raw clock, optional
  so older versions interoperate); each device follows the median of all clocks, its own
  included. Windows uses it through `time_format::now_ms`, Android through `Session.now()`
  (offset returned by the native `poll`). User tested on all four: almost no difference left.
- Pomodoro round dots are filled circles (red up to the current round, grey after): the
  software renderer draws thin round borders with an uneven thickness, so no rings anywhere.
- "Start on its own each day" switch is now on the Pomodoro tab's first screen and in the tray menu.
- Tray visibility remains a Windows user preference: drag the icon out of the hidden-icons menu to keep it beside the clock.

## Android preview

- On `main` (merged from `android-preview`): Android 11+ ARM64 app in `android/`, targeted at HONOR 400 Lite / Android 16.
- Native Rust adapter reuses the existing Windows Sync worker/protocol. Native Android UI,
  accessibility overlay, optional administrator uninstall friction, Detox/Pomodoro, Keystore pairing.
- 4 Java schedule tests and 3 native protocol tests pass. APK builds, signature verifies, Android
  Lint has no errors; native library uses 16 KB alignment. User verified a one-minute Detox and automatic unlock on the HONOR 400 Lite (Android 16).
  The phone appears online in Windows Sync after pairing. Starting Detox from either device locks both.
  User also verified synchronized Pomodoro from the phone: both devices lock after 25 minutes,
  unlock after the 5-minute break and start the next focus round.
- APK 0.1.0-alpha2 brings the Windows-style Detox, Pomodoro and Sync tabs to Android, with duration presets, a focus timer and a separate Settings menu. Android build, unit tests and Lint pass. User reviewed all three tabs on the HONOR and confirmed the PC remains paired and online after upgrading.
- F-Droid preparation remains open.
- From v2.8.4 the APK ships in every GitHub release, with the Windows version number
  (user's choice), signed with a release key the user creates and stores as repository secrets
  (see android/README.md). The secrets are set; a manual Release run on 2026-11-07 built and
  signed the APK (certificate SHA-256 bb95061f…dd00). Switching the phone from the debug build to
  the signed one needs one uninstall and a new pairing.

## winget

- Package `telcoray.DigitalDetox`. Last version sent: **2.16.0** (2026-12-24, PR #516320 on
  microsoft/winget-pkgs, merged 2026-12-24). Before that 2.14.1 is ours; 2.15.0 is there too, sent by
  someone else (`pl4nty`): check for an open PR before sending one.
- From 2.7.0 on, the user chose not to send every release to winget, to avoid flooding the
  reviewers. The `winget` workflow is disabled in GitHub Actions; releases are published without it.
- To catch up: re-enable the workflow, or run it by hand with the latest tag (Actions → winget →
  Run workflow). It needs the `WINGET_TOKEN` secret, already set. Only when the user asks.
- For 2.9.0 it was enabled, run by hand and disabled again. If it fails with "The forked
  repository could not be synced", the user clicks Sync fork on github.com/telcoray/winget-pkgs
  (the local gh token lacks the `workflow` scope that syncing needs), then it's run again.

## Decisions

- Fewer releases (user agreed, 2026-12-21, after 8 in about a week): group changes together, and
  test what's marked "not yet tested" on the real devices before publishing or adding features.
- `AGENTS.md`, `CLAUDE.md` and `NOTES.md` are committed, so every agent (and every worktree) sees
  the same rules and state. `ROADMAP.md` stays local only.

- v2 is a rewrite in Rust + Slint of the v1 C#/WPF app (still at tag `v1.0.1`).
- The breathing guide follows Buteyko's reduced breathing (2 s in, 3 s out, 4 s pause) and is
  deliberately left unexplained in the app. An explanation may be added later.
- Pomodoro red: `#ED1D25`, chosen by the user ("for now").
- Sync works on the local network only, no account or server; pairing with a 6-digit code (SPAKE2),
  messages signed with HMAC.

## Open / ideas

- Screenshots (`screenshots/`, copied to `docs/assets/screenshots/`) were redone on 2026-12-29, after the
  user saw they were older than the app. Rendered without opening it: a throwaway crate compiles
  `ui/app.slint` and draws the windows with Slint's `MinimalSoftwareWindow` and sample data (400x480 at
  2x; lock screen 3840x2160 at 1.75x, halved). Redo them when the UI changes, and raise `?v=` in docs/.
- Sync away from the home Wi-Fi (asked by the user, 2026-12-29; only studied, nothing decided).
  Suggested: an optional, off-by-default encrypted relay (e.g. Cloudflare), LAN first, starting with a
  prototype for status and requests only. Needs: encryption (packets are only signed), protection from
  replayed State messages, a clock correction that allows for delay, and the user's OK to run a server.
- Next: test the rest marked "not yet tested", and the 90-minute break being on in a new
  installation of 2.15.2 on a real device.
- A set-time lock, or a detox from a paired PC, still covers the navigation app while driving.
  Putting it off while navigating would be a way around the lock: to be decided with the user.
- Code signing with SignPath: looked into, set aside for now. Until then SmartScreen warns on
  first run.

## Known limitations

- Ctrl+Alt+Del can't be blocked by any app (documented in the README).
