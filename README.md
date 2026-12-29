<p align="center">
  <img src="assets/logo.png" alt="Digital Detox logo" width="128" />
</p>

<h1 align="center">Digital Detox</h1>

<p align="center">
  A small Windows and Android app that locks your screen for a set amount of time, so you actually take that break.<br />
  <a href="https://telcoray.github.io/DigitalDetox/">Website</a> · <a href="https://github.com/telcoray/DigitalDetox/releases">Download</a>
</p>

---

![Lock screen](screenshots/lock-screen.png)

## Features

- **Pick a duration** from 1 to 999 minutes, or use the quick presets (5, 15, 25, 45, 60 min), and see right away when it will end
- **Pomodoro mode**: 25 minutes of focus with the PC free, then the screen locks for a 5-minute break (15 minutes after every 4th round). Includes quick presets (15/3, 25/5, 50/10) or custom times, and can stop by itself after a number of rounds. A small reminder appears in the corner a minute before each break, and the tray icon shows how long is left. It can also start by itself the first time you use the PC each day, and the focus time pauses by itself when none of your devices is in use
- **Set times**: lock the PC at the times and on the days you choose, e.g. at 13:00 for 30 minutes on weekdays, with a minute's notice
- **Break reminder** (on by default, can be turned off): after 90 minutes of continuous use on a PC, or 45 on an Android phone or tablet (time in a navigation app doesn't count), offers a 10-minute break
- **Sync your devices**: pair your PC, laptop, phone and tablet once with a 6-digit code, and a detox or a Pomodoro started on one starts on the others too, with the breaks locking all of them at the same moment, even if their clocks are a few seconds apart. You can also pair other people's devices on the same Wi-Fi with a role: **Partner** (see status and suggest breaks), **Child** (see status and start a detox), or **Friend** (suggest breaks while keeping status private). Click or tap a device's name to give it one you'll recognize. On Android, leaving your home Wi-Fi (onto mobile data) stops following a remote Pomodoro after a minute and re-syncs automatically when you return. It works on your local network only, with no account or server
- **Full-screen lock** that stays on top until the timer ends, with a countdown, progress bar and unlock time
- **The screen switches off gradually**: it dims as soon as the detox starts (on laptops the brightness drops to the minimum), turns black after three minutes without input, and on desktop PCs the monitor is switched off a couple of minutes later. Press **+5 minutes** to keep it on for longer, move the mouse to see the timer again, or press **Turn off screen** to go dark right away. Everything comes back at the end.
- **Breathing guide**: a circle above the timer grows and shrinks between two fixed rings at the pace of Buteyko's reduced breathing (2 s in, 3 s out, 4 s pause). It moves at a steady speed, so you can tell how long each breath will last
- **No pauses**: the PC is kept from going to sleep until the detox is over
- **All monitors covered**: secondary screens get their own overlay with the timer
- **Shortcuts blocked** while locked: Windows key, Alt+Tab, Alt+F4, Alt+Esc, Ctrl+Esc and Ctrl+Shift+Esc. The taskbar is hidden on every monitor, and the Start menu is closed right away if it opens
- **A calming message** picked at random for each session
- **Unlocks automatically** when the time is up
- **Emergency exit**: available if you really need your computer back, capped at 7 exits per day shared across paired devices
- **In-app updates**: checks GitHub Releases, offers a one-click Update button on both Windows and Android, and shows a dismissible "What's new" summary after updating
- **English and Italian**: automatically follows your Windows or Android system language
- **Lives in the system tray**: closing or minimizing the window keeps the app in the system tray. Left-click the tray icon to open it, right-click the tray icon to start a detox or a Pomodoro right away, turn the daily Pomodoro or syncing on or off, or quit
- **Start with Windows** (optional): choose it during installation or tick it in the tray menu, and the app starts at sign-in, quietly in the system tray
- **Lightweight**: a single ~12 MB executable that uses about 5 MB of memory, no administrator rights needed

## Download

From the [Releases page](https://github.com/telcoray/DigitalDetox/releases), pick one:

- **Installer** (`DigitalDetox-vX.Y.Z-setup-x64.exe`): adds Digital Detox to the Start menu, optionally to the desktop, and to Windows' list of installed apps for easy removal. No administrator rights needed.
- **Portable** (`DigitalDetox-vX.Y.Z-win-x64.zip`): unzip it anywhere and run `DigitalDetox.exe`. Nothing else to install.
- **Android preview** (`DigitalDetox-vX.Y.Z-android-arm64.apk`): for Android 11 or later. Open the file on your phone and allow installing from that source when Android asks; [android/README.md](android/README.md) explains the permissions it needs. It syncs with the Windows app like a second PC.

Since the files aren't code-signed, Windows SmartScreen may warn you the first time: click **More info → Run anyway**.

## Build from source

Requires Windows 10 or 11, [Rust](https://rustup.rs/) (stable) and the Visual Studio C++ Build Tools (the Rust installer offers to install them).

```bash
git clone https://github.com/telcoray/DigitalDetox.git
cd DigitalDetox
cargo run
```

To create an optimized build (`target/release/digital-detox.exe`):

```bash
cargo build --release
```

The UI is drawn by [Slint](https://slint.dev/)'s software renderer, which keeps memory usage very low. To try the GPU-based Skia renderer instead (bigger executable, more memory, needs the Visual Studio **2022** C++ Build Tools):

```bash
cargo run --no-default-features --features skia
```

### Project layout

```
ui/          Slint files describing the windows (main window, lock screen, secondary monitors)
src/
  main.rs             app start-up and main window
  session.rs          one detox session: lock screen, timer, monitors, emergency exit
  pomodoro.rs         the Pomodoro cycle of work rounds and breaks
  plan_editor.rs      "Change times": the Pomodoro's lengths and rounds
  reminder.rs         the card in the corner ("Break in 1 minute" and the others)
  auto_pomodoro.rs    the Pomodoro that starts by itself each day
  schedule.rs         the Schedule tab: detoxes at set times
  break_reminder.rs   the break offered after a long stretch at the PC
  sharing.rs          what to do when a paired device starts or stops something
  sync/               pairing and talking to paired devices on the local network
  updater.rs          in-app check and one-click update from GitHub Releases
  i18n.rs             automatic English / Italian UI localization
  keyboard_hook.rs    blocking of system shortcuts
  single_instance.rs  only one copy of the app at a time
assets/      logo and icon
android/     Android app (see android/README.md)
docs/        GitHub Pages website (https://telcoray.github.io/DigitalDetox/)
```

## How to use

<img src="screenshots/main-window.png" alt="Main window" width="320" align="right" />

1. Enter how many minutes you want to disconnect, or click a preset
2. Click **Start detox** (or press Enter)
3. Step away from the screen; it unlocks by itself when the timer reaches zero

<br clear="right" />

### Pomodoro

<img src="screenshots/pomodoro.png" alt="Pomodoro tab" width="320" align="right" />

Open the **Pomodoro** tab and click **Start Pomodoro**:

1. Work for 25 minutes with your PC free
2. A minute before the break, a small reminder appears in the corner so you can save your work
3. The screen locks for a 5-minute break, then the next round starts by itself. Every 4th break lasts 15 minutes

It keeps going round after round until you click **Stop**, here or in the tray menu. **Pause** freezes the countdown until you click **Resume**.

Click **Change times**, under the timer, to choose the minutes of focus, of the short and of the long break, after how many rounds the long break comes, and, if you like, after how many rounds the Pomodoro stops by itself. Paired devices follow the times of the device where the Pomodoro was started.

With **Start on its own each day**, above the button or in the tray menu, the first time you use the PC each day a card counts down 30 seconds and then starts the Pomodoro, on your paired devices too. Click **Not today** to skip it. In new installations it's on for PCs and laptops (from the day after installing) and off for phones and tablets.

The focus time counts only while you use one of your devices. When your PC is locked (Win+L) and your phone's screen is off or locked, even with music playing, it stops, and it goes on when you unlock any of them. Breaks aren't paused.

<br clear="right" />

### Set times

<img src="screenshots/schedule.png" alt="Schedule tab" width="320" align="right" />

Open the **Schedule** tab, click **Add a time**, type the time (e.g. 13:00) and how many minutes, pick the days of the week, then click **Save**. On those days, a minute before that time, a card in the corner counts down: click **Start now** to lock right away, or **Skip** to let it go this time. Set times lock this PC only, and are skipped during a Pomodoro, which has breaks of its own.

Further down in the same tab, **Break after 90 minutes** offers a 10-minute break after 90 minutes at the PC without a pause (stepping away for 5 minutes counts as one). Click **Take a break** to lock the screen, or **Later** to be asked again in 15 minutes. It's on by default in new installations.

On Android phones and tablets it's **Break after 45 minutes**, and the offer comes as a notification. Time in a navigation app, like Google Maps or Waze, doesn't count, so it isn't offered while you're driving.

<br clear="right" />

### Sync with your other devices

<img src="screenshots/sync.png" alt="Sync tab" width="320" align="right" />

1. Install Digital Detox on both devices, connected to the same network
2. On one, open the **Sync** tab and click **Pair a device**: it shows a 6-digit code
3. On the other, click **Enter a code**, type it and click **Pair**

From then on, a detox or a Pomodoro started on either device starts on both, and **Stop Pomodoro** stops both. A device that was asleep or switched off catches up when it's back. Turn **Sync with paired devices** off on a device to leave it out for a while.

The code itself never travels over the network, and everything the devices send each other is signed with a key only they have. Someone else's device (Partner, Child or Friend) gets a separate key, so it never hears or affects your other devices. The first time, Windows Firewall asks to let Digital Detox use the network: allow it on private networks. The emergency exit unlocks only the device it's used on.

### Emergency exit

Press **Ctrl+Shift+X** three times in a row (within 2 seconds of each other). An **Emergency Exit** button appears; click it and confirm to end the session early.

There are **7 emergency exits a day** (the day starts at 5:00), shared by all your paired devices: the lock screen says how many are left, and once they're used up the session can only run to its end. Each device remembers the exits it knows of and passes them on, so a device that was off catches up when it's back on the network.

<br clear="right" />

## Limitations

Digital Detox is meant to help you keep a commitment, not to be an unbreakable lock. **Ctrl+Alt+Del** is handled by Windows itself and can't be blocked by any application, so it is always possible to sign out, lock or restart the PC.

## History

Version 2 is a rewrite in Rust with [Slint](https://slint.dev/). Version 1 was written in C# with WPF on .NET; its code is still available at the [`v1.0.1` tag](https://github.com/telcoray/DigitalDetox/tree/v1.0.1).

## License

[MIT](LICENSE)
