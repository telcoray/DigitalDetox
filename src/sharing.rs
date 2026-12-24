//! The app's side of syncing with paired devices (the network side is in sync/): what to tell
//! them when something starts here, and what to do when one of them starts something.
//!
//! Every change carries a `Version` (when, and on which device): the most recent one wins
//! everywhere. A change that arrives while this device is locked waits until the lock ends,
//! so another device can never unlock this one early; the emergency exit, likewise, only
//! unlocks the device it's used on. Emergency exits are limited to `EXITS_PER_DAY` a day among
//! all your paired devices: each one passes on the exits it knows of with every announcement.
//!
//! All this is between your own devices. Other people's (`Role` other than `Own`) only see what
//! this one is doing, if their role allows it, and can send a request, see `Event::Request`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ModelRc, SharedString, Timer, VecModel};

use crate::reminder::{Reminder, Tone};
use crate::session::SessionKind;
use crate::sync::{self, Config, Event, Exit, Group, Link, Role, Shared, Version};
use crate::{Action, App, SyncDevice, i18n, time_format};

/// A device counts as online if it was heard from this recently (it announces every 3 s)
const ONLINE_FOR: Duration = Duration::from_secs(10);
/// A detox with less than this left isn't worth locking for
const MIN_DETOX: Duration = Duration::from_secs(5);

/// What the Sync tab shows, see `pairing-mode` in main_window.slint
#[derive(Clone, Copy, PartialEq)]
enum Pairing {
    None = 0,
    ShowingCode = 1,
    TypingCode = 2,
    Joining = 3,
}

pub struct Sharing {
    config: RefCell<Config>,
    // The network thread, started once this device is paired or starts pairing
    net: RefCell<Option<sync::Sync>>,
    // The activity this device follows, and when it was decided
    current: Cell<(Version, Shared)>,
    // A paired device changed the activity while this one was locked
    apply_after_lock: Cell<bool>,
    // When the lock on screen ends, for the people who can see this device's status
    lock_ends_at: Cell<u64>,
    // When each paired device was last heard from
    seen: RefCell<HashMap<u64, Instant>>,
    // Whether your own devices are in use, as far as they said
    in_use: RefCell<HashMap<u64, Option<bool>>>,
    // Last reported activity per peer, for status display (never shown for Friend)
    peer_shared: RefCell<HashMap<u64, Shared>>,
    // Active corner card for an incoming detox suggestion
    suggestion_card: RefCell<Option<Reminder>>,
    // Code currently shown while inviting, so changing the role chip keeps the same code
    invite_code: RefCell<Option<String>>,
    pairing: Cell<Pairing>,
}

impl Sharing {
    pub fn load() -> Self {
        Self {
            config: RefCell::new(Config::load()),
            net: RefCell::default(),
            current: Cell::new((Version::default(), Shared::Idle)),
            apply_after_lock: Cell::new(false),
            lock_ends_at: Cell::new(0),
            seen: RefCell::default(),
            in_use: RefCell::default(),
            peer_shared: RefCell::default(),
            suggestion_card: RefCell::default(),
            invite_code: RefCell::default(),
            pairing: Cell::new(Pairing::None),
        }
    }

    pub fn card_shown(&self) -> bool {
        self.suggestion_card.borrow().is_some()
    }

    fn is_online(&self, device: u64) -> bool {
        self.seen.borrow().get(&device).is_some_and(|t| t.elapsed() < ONLINE_FOR)
    }
}

/// Connects the Sync tab, and starts listening if this device is already paired
pub fn setup(app: &Rc<App>) {
    let window = &app.window;
    window.on_sync_toggled(|| crate::with_app(toggle));
    window.on_pair_clicked(|| crate::with_app(invite));
    window.on_pairing_role_changed(|idx| crate::with_app(|app| update_invite_role(app, idx)));
    window.on_peer_action_clicked(|id, mins, enforce| {
        crate::with_app(|app| send_peer_action(app, &id, mins, enforce));
    });
    window.on_rename_device(|id, name| crate::with_app(|app| rename(app, &id, &name)));
    window.on_enter_code_clicked(|| {
        crate::with_app(|app| {
            app.window.set_code_text(SharedString::new());
            set_pairing(app, Pairing::TypingCode, "");
        })
    });
    window.on_join_code(|code| crate::with_app(|app| join(app, &code)));
    window.on_cancel_pairing(|| {
        crate::with_app(|app| {
            if let Some(net) = app.sharing.net.borrow().as_ref() {
                net.cancel_pairing();
            }
            set_pairing(app, Pairing::None, "");
        })
    });
    window.on_unpair_clicked(|| crate::with_app(unpair));

    if app.sharing.config.borrow().is_paired() {
        start_net(app);
    }
    if app.sharing.config.borrow().pair_again {
        window.set_pairing_status(
            i18n::pick(
                "For safety after this update, pair your devices again.",
                "Per sicurezza, dopo questo aggiornamento abbina di nuovo i dispositivi.",
            )
            .into(),
        );
    }
    update_view(app);
}

/// Something started or stopped on this device: paired devices follow
pub fn publish(app: &App, shared: Shared) {
    let device = app.sharing.config.borrow().device;
    let version = Version { time: time_format::now_ms(), device };
    app.sharing.current.set((version, shared));
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.publish(version, shared);
    }
}

/// The Pomodoro paused or resumed by itself (see `pomodoro::LockPause`). Only a step newer than
/// the state it changes, so anything done by hand on another device meanwhile wins. The phone's
/// steps are of 1: if both pause at the same moment, this one's counts everywhere.
pub fn publish_auto(app: &App, shared: Shared) {
    let mut version = app.sharing.current.get().0;
    version.time += 2;
    app.sharing.current.set((version, shared));
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.publish(version, shared);
    }
}

/// Whether the Pomodoro is paused because no device was in use, rather than by hand
pub fn paused_away(app: &App) -> bool {
    matches!(app.sharing.current.get().1, Shared::Pomodoro { paused_at: Some(_), away: true, .. })
}

pub fn set_in_use(app: &App, in_use: bool) {
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.set_in_use(in_use);
    }
}

/// Whether someone is using another of your own devices that's online
pub fn others_in_use(app: &App) -> bool {
    let sharing = &app.sharing;
    let config = sharing.config.borrow();
    config.enabled
        && sharing.in_use.borrow().iter().any(|(&device, &in_use)| {
            // A version too old to say: a computer may be in use, a phone usually isn't
            let form = config.peers.iter().find(|p| p.id == device).and_then(|p| p.form);
            sharing.is_online(device)
                && in_use.unwrap_or(matches!(form, Some(sync::Form::Desktop | sync::Form::Laptop)))
        })
}

pub fn on_event(app: &Rc<App>, event: Event) {
    let sharing = &app.sharing;
    match event {
        Event::Remote { role, device, name, form, version, shared, exits, in_use } => {
            sharing.seen.borrow_mut().insert(device, Instant::now());
            sharing.peer_shared.borrow_mut().insert(device, shared);
            if role == Role::Own {
                sharing.in_use.borrow_mut().insert(device, in_use);
            } else {
                sharing.in_use.borrow_mut().remove(&device);
            }
            let mut config = sharing.config.borrow_mut();
            if config.remember_peer(device, &name, form, |id| sharing.is_online(id)) {
                config.save();
            }
            let enabled = config.enabled;
            drop(config);
            if enabled && role == Role::Own {
                remember_exits(app, &exits);
            }
            if enabled && role == Role::Own && version > sharing.current.get().0 {
                log!("[sync] following {name}: {shared:?}");
                sharing.current.set((version, shared));
                // Passed on as is, so a device that only hears this one catches up too
                if let Some(net) = sharing.net.borrow().as_ref() {
                    net.publish(version, shared);
                }
                if app.session.borrow().is_some() {
                    sharing.apply_after_lock.set(true);
                } else {
                    apply(app);
                }
            }
        }
        Event::Request { from, from_name, minutes, enforce } => {
            // Whether `from` may ask this was already checked (sync/mod.rs)
            if !sharing.config.borrow().enabled || app.session.borrow().is_some() {
                return;
            }
            if enforce {
                log!("[sync] enforced detox ({minutes} min) from {from_name}");
                dismiss_suggestion(app);
                lock_here(app, minutes);
            } else {
                if crate::card_shown(app) {
                    return;
                }
                log!("[sync] detox suggestion ({minutes} min) from {from_name}");
                let message = if i18n::is_italian() {
                    format!("Ti propone una pausa di {minutes} minuti.")
                } else {
                    format!("Suggests a {minutes}-minute break.")
                };
                let name = sharing.config.borrow().display_name(from, &from_name).to_owned();
                let card = Reminder::ask(
                    Tone::Detox,
                    &name,
                    &format!("{minutes} min"),
                    &message,
                    (
                        i18n::pick("Accept", "Accetta"),
                        move || {
                            Timer::single_shot(Duration::ZERO, move || {
                                crate::with_app(|app| accept_suggestion(app, minutes));
                            });
                        },
                    ),
                    (
                        i18n::pick("Later", "Più tardi"),
                        || {
                            Timer::single_shot(Duration::ZERO, || crate::with_app(dismiss_suggestion));
                        },
                    ),
                );
                if let Ok(card) = card {
                    *app.sharing.suggestion_card.borrow_mut() = Some(card);
                }
            }
        }
        Event::Paired { device, name, group, role } => {
            log!("[sync] paired with {name} as {role:?}");
            let mut config = sharing.config.borrow_mut();
            let online = |id| sharing.is_online(id);
            if role == Role::Own {
                if let Some(group) = &group {
                    // The device where the code was typed joins the other's group
                    config.set_group(Some(group));
                }
                config.add_own(device, &name, online);
            } else if let Some(group) = &group {
                config.add_link(&Link { peer: device, role, group: group.clone() }, &name, online);
            }
            config.enabled = true;
            config.save();
            let links = config.links();
            let name = config.display_name(device, &name).to_owned();
            drop(config);
            sharing.seen.borrow_mut().insert(device, Instant::now());
            *sharing.invite_code.borrow_mut() = None;
            if let Some(net) = sharing.net.borrow().as_ref() {
                if role == Role::Own && group.is_some() {
                    net.set_group(group);
                }
                net.set_links(links);
                net.set_enabled(true);
            }
            let status = if i18n::is_italian() { format!("Abbinato a {name}") } else { format!("Paired with {name}") };
            set_pairing(app, Pairing::None, &status);
        }
        Event::PairingFailed(reason) => {
            log!("[sync] pairing failed: {reason}");
            // Where the code was typed, let it be typed again
            let next = if sharing.pairing.get() == Pairing::Joining { Pairing::TypingCode } else { Pairing::None };
            set_pairing(app, next, i18n::pairing_failed(reason));
        }
    }
    update_view(app);
}

/// How many emergency exits are left today, on this device and its paired devices together
pub fn exits_left(app: &App) -> usize {
    sync::exits_left(&app.settings.borrow().emergency_exits, time_format::day_start_ms(chrono::Local::now()))
}

/// The emergency exit was confirmed: counts it and returns true, or false if none are left today
pub fn use_exit(app: &App) -> bool {
    let left = exits_left(app);
    if left == 0 {
        log!("[emergency] refused: none left today");
        return false;
    }
    let exit = Exit { at: time_format::now_ms(), device: app.sharing.config.borrow().device };
    log!("[emergency] exit used, {} left today", left - 1);
    remember_exits(app, &[exit]);
    true
}

/// Saves exits used here or heard of, and passes the new ones on
fn remember_exits(app: &App, exits: &[Exit]) {
    let mut settings = app.settings.borrow_mut();
    if !sync::merge_exits(&mut settings.emergency_exits, exits, time_format::now_ms()) {
        return;
    }
    settings.save();
    drop(settings);
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.add_exits(exits.to_vec());
    }
}

/// The lock screen has closed: catch up with what paired devices did meanwhile
pub fn after_lock(app: &Rc<App>) {
    if app.sharing.apply_after_lock.replace(false) {
        apply(app);
    }
}

/// Makes this device do what `current` says
fn apply(app: &Rc<App>) {
    match app.sharing.current.get().1 {
        Shared::Idle => crate::stop_pomodoro(app),
        Shared::Pomodoro { start, paused_at, plan, .. } => {
            let running = app
                .pomodoro
                .borrow()
                .as_ref()
                .map(|run| (run.tracker.start_ms(), run.tracker.paused_at(), run.tracker.plan()));
            if running != Some((start, paused_at, plan.sane())) {
                crate::run_pomodoro(app, start, paused_at, plan);
            }
        }
        Shared::Detox { ends_at } => {
            let left = Duration::from_millis(ends_at.saturating_sub(time_format::now_ms()));
            if left >= MIN_DETOX {
                crate::stop_pomodoro(app);
                crate::start_lock(app, left, SessionKind::Detox);
            }
        }
    }
}

/// "Sync with paired devices", in the Sync tab or the tray menu
pub fn toggle(app: &Rc<App>) {
    let mut config = app.sharing.config.borrow_mut();
    if !config.is_paired() {
        return;
    }
    config.enabled = !config.enabled;
    config.save();
    let enabled = config.enabled;
    drop(config);
    log!("[sync] sync turned {}", if enabled { "on" } else { "off" });
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.set_enabled(enabled);
    }
    update_view(app);
}

fn role_from_index(idx: i32) -> Role {
    match idx {
        1 => Role::Partner,
        2 => Role::Child,
        3 => Role::Friend,
        _ => Role::Own,
    }
}

/// "Pair a device": shows a code to type on the other device
fn invite(app: &Rc<App>) {
    let mut config = app.sharing.config.borrow_mut();
    let group = config.group().unwrap_or_else(|| {
        let group = Group::random();
        config.set_group(Some(&group));
        config.save();
        group
    });
    drop(config);
    if !start_net(app) {
        return;
    }
    let code = sync::random_code();
    let role = role_from_index(app.window.get_pairing_role());
    *app.sharing.invite_code.borrow_mut() = Some(code.clone());
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.set_group(Some(group));
        net.invite(code.clone(), role);
    }
    // Shown as "482 913", easier to read and type
    app.window.set_pairing_code(format!("{} {}", &code[..3], &code[3..]).into());
    set_pairing(app, Pairing::ShowingCode, "");
}

fn update_invite_role(app: &Rc<App>, idx: i32) {
    if app.sharing.pairing.get() != Pairing::ShowingCode {
        return;
    }
    if let Some(code) = app.sharing.invite_code.borrow().clone()
        && let Some(net) = app.sharing.net.borrow().as_ref()
    {
        net.invite(code, role_from_index(idx));
    }
}

fn send_peer_action(app: &Rc<App>, target_id: &str, minutes: i32, enforce: bool) {
    let Ok(target) = target_id.parse::<u64>() else { return };
    if minutes <= 0 {
        return;
    }
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.send_request(target, minutes as u32, enforce);
        let msg = if enforce {
            if i18n::is_italian() { format!("Detox inviato ({minutes} min)") } else { format!("Detox sent ({minutes} min)") }
        } else if i18n::is_italian() {
            format!("Proposta inviata ({minutes} min)")
        } else {
            format!("Suggestion sent ({minutes} min)")
        };
        app.window.set_pairing_status(msg.into());
    }
}

/// A name for the device used only here; empty for its own one
fn rename(app: &Rc<App>, id: &str, name: &str) {
    let Ok(id) = id.parse::<u64>() else { return };
    let mut config = app.sharing.config.borrow_mut();
    config.set_nickname(id, name);
    config.save();
    drop(config);
    update_view(app);
}

fn accept_suggestion(app: &Rc<App>, minutes: u32) {
    dismiss_suggestion(app);
    if app.session.borrow().is_some() {
        return;
    }
    lock_here(app, minutes);
}

/// A detox someone else asked for: on this device only. A Pomodoro shared with your own devices
/// goes on there, and here again after the lock.
fn lock_here(app: &Rc<App>, minutes: u32) {
    if app.pomodoro.borrow().is_some() {
        crate::stop_pomodoro(app);
        app.sharing.apply_after_lock.set(true);
    }
    crate::start_lock(app, Duration::from_secs(minutes as u64 * 60), SessionKind::Detox);
}

/// A lock has started on this device, for whatever reason
pub fn lock_started(app: &App, duration: Duration) {
    app.sharing.lock_ends_at.set(time_format::now_ms() + duration.as_millis() as u64);
    update_status(app);
}

/// Tells the people whose role lets them see it what this device is doing
fn update_status(app: &App) {
    let net = app.sharing.net.borrow();
    let Some(net) = net.as_ref() else { return };
    let pomodoro = app.pomodoro.borrow().as_ref().map(|run| Shared::Pomodoro {
        away: false,
        start: run.tracker.start_ms(),
        paused_at: run.tracker.paused_at(),
        plan: run.tracker.plan(),
    });
    let status = match pomodoro {
        Some(pomodoro) => pomodoro,
        None if app.session.borrow().is_some() => Shared::Detox { ends_at: app.sharing.lock_ends_at.get() },
        None => Shared::Idle,
    };
    net.set_status(status);
}

fn dismiss_suggestion(app: &Rc<App>) {
    app.sharing.suggestion_card.borrow_mut().take();
}

/// The code from the other device has been typed
fn join(app: &Rc<App>, text: &str) {
    let code: String = text.chars().filter(char::is_ascii_digit).collect();
    if code.len() != 6 {
        return set_pairing(app, Pairing::TypingCode, i18n::pick("The code has 6 digits.", "Il codice ha 6 cifre."));
    }
    if !start_net(app) {
        return;
    }
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.join(code);
    }
    set_pairing(
        app,
        Pairing::Joining,
        i18n::pick("Looking for the other device…", "Cerco l'altro dispositivo…"),
    );
}

fn unpair(app: &Rc<App>) {
    let mut config = app.sharing.config.borrow_mut();
    config.unpair();
    config.save();
    drop(config);
    log!("[sync] unpaired");
    if let Some(net) = app.sharing.net.borrow().as_ref() {
        net.set_group(None);
        net.set_links(Vec::new());
    }
    set_pairing(
        app,
        Pairing::None,
        i18n::pick("This device is no longer paired.", "Questo dispositivo non è più abbinato."),
    );
}

/// Starts the network thread if it isn't running. False if the network can't be used.
fn start_net(app: &Rc<App>) -> bool {
    if app.sharing.net.borrow().is_some() {
        return true;
    }
    let config = app.sharing.config.borrow();
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into());
    let form = if crate::power::has_battery() { sync::Form::Laptop } else { sync::Form::Desktop };
    let started = sync::Sync::start(config.device, name, form, config.group(), config.links(), config.enabled, |event| {
        crate::dispatch(Action::Sync(event))
    });
    drop(config);
    match started {
        Ok(net) => {
            let (version, shared) = app.sharing.current.get();
            net.publish(version, shared);
            net.add_exits(app.settings.borrow().emergency_exits.clone());
            *app.sharing.net.borrow_mut() = Some(net);
            true
        }
        Err(e) => {
            log!("[sync] can't use the network: {e}");
            let msg = if i18n::is_italian() {
                format!("Impossibile usare la rete: {e}")
            } else {
                format!("Can't use the network: {e}")
            };
            set_pairing(app, Pairing::None, &msg);
            false
        }
    }
}

fn set_pairing(app: &App, pairing: Pairing, status: &str) {
    app.sharing.pairing.set(pairing);
    app.window.set_pairing_mode(pairing as i32);
    app.window.set_pairing_status(status.into());
    if pairing != Pairing::None {
        app.window.set_tab(3);
    }
}

fn role_label(role: Role) -> &'static str {
    match role {
        Role::Own | Role::Other => "",
        Role::Partner => "Partner",
        Role::Child => i18n::pick("Child", "Figlio"),
        Role::Parent => i18n::pick("Parent", "Genitore"),
        Role::Friend => i18n::pick("Friend", "Amico"),
    }
}

fn peer_status(shared: Option<Shared>) -> &'static str {
    match shared {
        Some(Shared::Detox { ends_at }) if ends_at > time_format::now_ms() => i18n::pick("in detox", "in detox"),
        Some(Shared::Pomodoro { paused_at: Some(_), .. }) => i18n::pick("paused", "in pausa"),
        Some(Shared::Pomodoro { .. }) => i18n::pick("in Pomodoro", "in Pomodoro"),
        _ => "",
    }
}

/// Refreshes the Sync tab and the tray menu
pub fn update_view(app: &App) {
    update_status(app);
    let config = app.sharing.config.borrow();
    let peer_shared = app.sharing.peer_shared.borrow();
    let mut any_own_online = false;
    let devices: Vec<SyncDevice> = config
        .sorted_peers()
        .into_iter()
        .map(|peer| {
            let online = app.sharing.is_online(peer.id);
            if online && peer.role == Role::Own {
                any_own_online = true;
            }
            let status = if online && !matches!(peer.role, Role::Friend | Role::Other) {
                peer_status(peer_shared.get(&peer.id).copied())
            } else {
                ""
            };
            SyncDevice {
                id: peer.id.to_string().into(),
                name: config.display_name(peer.id, &peer.name).into(),
                real_name: peer.name.as_str().into(),
                online,
                form: match peer.form {
                    Some(sync::Form::Desktop) => "desktop",
                    Some(sync::Form::Laptop) => "laptop",
                    Some(sync::Form::Tablet) => "tablet",
                    Some(sync::Form::Phone) => "phone",
                    Some(sync::Form::Other) | None => "",
                }
                .into(),
                role: role_label(peer.role).into(),
                status: status.into(),
                can_suggest: config.enabled && online && matches!(peer.role, Role::Partner | Role::Friend),
                can_enforce: config.enabled && online && peer.role == Role::Child,
            }
        })
        .collect();
    let has_group = config.is_paired();
    let paired = !devices.is_empty();
    let any_online = config.enabled && any_own_online;
    let window = &app.window;
    window.set_sync_paired(paired);
    window.set_sync_has_group(has_group);
    window.set_sync_enabled(config.enabled);
    window.set_sync_has_online(any_online);
    if !any_online {
        window.set_detox_local_only(false);
    }
    window.set_sync_devices(ModelRc::new(VecModel::from(devices)));
    if let Some(tray) = &app.tray {
        tray.set_sync(paired, config.enabled);
    }
}
