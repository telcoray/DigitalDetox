//! Syncing with paired devices on the same network: starting a detox or a Pomodoro on one
//! starts it on the others too.
//!
//! A background thread owns the UDP socket. It broadcasts this device's shared activity every
//! few seconds and on every change, passes on what the other devices announce, and runs the
//! pairing exchange.
//!
//! Windows Firewall often blocks packets that arrive unasked (on a laptop whose network is set
//! as public, or when its prompt was dismissed), but it lets through a direct answer to a
//! broadcast for a few seconds. So whatever a device hears, it answers at once, straight to the
//! sender: the pairing steps, and its own activity in reply to another device's. Decisions (which activity wins, when to lock) are made on the UI thread
//! in main.rs, which talks to the thread through `Sync` and receives `Event`s.

mod clock;
mod config;
mod net;
mod protocol;

use std::collections::HashMap;
use std::net::{SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use spake2::{Ed25519Group, Spake2};

pub use clock::now_ms;
// For the Android build, which passes it on to Java
#[allow(unused_imports)]
pub use clock::offset_ms as clock_offset_ms;
pub use config::Config;
pub use protocol::{EXITS_PER_DAY, Exit, Form, Group, Plan, Role, Shared, Version, exits_left, merge_exits, random_code};
use protocol::{Message, PORT};

/// How often the current activity is broadcast, so devices that wake up or join catch up
const ANNOUNCE_EVERY: Duration = Duration::from_secs(3);
/// How long a pairing code stays valid
const CODE_VALID_FOR: Duration = Duration::from_secs(120);
/// How long the device where the code was typed waits for an answer
const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// After answering, how long the inviter waits for the proof that the code was right
const DONE_TIMEOUT: Duration = Duration::from_secs(10);
/// Devices heard from this recently also get every message sent straight to their address
const KNOWN_FOR: Duration = Duration::from_secs(60);

/// Something the other devices said, passed on to the UI thread
#[derive(Clone, Debug)]
pub enum Event {
    /// A paired device announced its activity, and the recent emergency exits it knows of
    Remote { device: u64, name: String, form: Option<Form>, version: Version, shared: Shared, exits: Vec<Exit> },
    /// A paired device suggested (`enforce = false`) or enforced (`enforce = true`) a detox on this device
    Request { from: u64, from_name: String, minutes: u32, enforce: bool },
    /// Pairing succeeded. `group` is set on the device where the code was typed: it joins it.
    /// `role` is the relationship this device should store for the newly paired peer.
    Paired { device: u64, name: String, group: Option<Group>, role: Role },
    PairingFailed(&'static str),
}

enum Command {
    Publish(Version, Shared),
    AddExits(Vec<Exit>),
    SendRequest { target: u64, minutes: u32, enforce: bool },
    SetEnabled(bool),
    SetGroup(Option<Group>),
    Invite(String, Role),
    Join(String),
    CancelPairing,
    // Android calls this when Wi-Fi changes so the new broadcast addresses take effect at once
    #[allow(dead_code)]
    RefreshNetwork,
}

/// Handle to the network thread; it stops when this is dropped
pub struct Sync {
    commands: Sender<Command>,
}

impl Sync {
    pub fn start(
        device: u64,
        name: String,
        form: Form,
        group: Option<Group>,
        enabled: bool,
        on_event: impl Fn(Event) + Send + 'static,
    ) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", PORT))?;
        socket.set_broadcast(true)?;
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        let (commands, receiver) = channel();
        let worker = Worker {
            socket,
            device,
            name,
            form,
            group,
            enabled,
            current: None,
            pairing: Pairing::None,
            broadcast: Vec::new(),
            broadcast_refreshed: None,
            known: HashMap::new(),
            last_announce: None,
            clocks: clock::Clocks::default(),
            exits: Vec::new(),
            seen_requests: Vec::new(),
        };
        std::thread::spawn(move || worker.run(receiver, on_event));
        log!("[sync] listening on UDP port {PORT}");
        Ok(Self { commands })
    }

    pub fn publish(&self, version: Version, shared: Shared) {
        let _ = self.commands.send(Command::Publish(version, shared));
    }

    /// Emergency exits to tell the paired devices about: used here, or saved from before
    pub fn add_exits(&self, exits: Vec<Exit>) {
        let _ = self.commands.send(Command::AddExits(exits));
    }

    /// Suggests (`enforce = false`) or enforces (`enforce = true`) a detox on one specific peer
    pub fn send_request(&self, target: u64, minutes: u32, enforce: bool) {
        let _ = self.commands.send(Command::SendRequest { target, minutes: minutes.clamp(1, 180), enforce });
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.commands.send(Command::SetEnabled(enabled));
    }

    pub fn set_group(&self, group: Option<Group>) {
        let _ = self.commands.send(Command::SetGroup(group));
    }

    /// Waits for a device to type `code`, then gives it the group key and `role`
    pub fn invite(&self, code: String, role: Role) {
        let _ = self.commands.send(Command::Invite(code, role));
    }

    /// Looks for the device showing `code` and joins its group
    pub fn join(&self, code: String) {
        let _ = self.commands.send(Command::Join(code));
    }

    pub fn cancel_pairing(&self) {
        let _ = self.commands.send(Command::CancelPairing);
    }

    #[allow(dead_code)]
    pub fn refresh_network(&self) {
        let _ = self.commands.send(Command::RefreshNetwork);
    }
}

enum Pairing {
    None,
    Inviting {
        code: String,
        role: Role,
        until: Instant,
        // Set once a device has answered: a code can be tried only once
        answered: Option<Answered>,
    },
    Joining {
        id: u64,
        state: Spake2<Ed25519Group>,
        hello: Vec<u8>,
        until: Instant,
        last_sent: Instant,
    },
}

struct Answered {
    pairing: u64,
    device: u64,
    name: String,
    reply: Vec<u8>,
    expected_done: Vec<u8>,
    at: Instant,
}

struct Worker {
    socket: UdpSocket,
    device: u64,
    name: String,
    form: Form,
    group: Option<Group>,
    enabled: bool,
    current: Option<(Version, Shared)>,
    pairing: Pairing,
    broadcast: Vec<std::net::Ipv4Addr>,
    broadcast_refreshed: Option<Instant>,
    // Addresses of the devices heard from, and when
    known: HashMap<SocketAddr, Instant>,
    last_announce: Option<Instant>,
    // How far the paired devices' clocks are from this one's
    clocks: clock::Clocks,
    // The recent emergency exits known here, passed on with every announcement
    exits: Vec<Exit>,
    // Recently handled request IDs, so duplicate UDP copies are ignored
    seen_requests: Vec<u64>,
}

impl Worker {
    fn run(mut self, commands: Receiver<Command>, on_event: impl Fn(Event)) {
        let mut buffer = [0u8; 4096];
        loop {
            loop {
                match commands.try_recv() {
                    Ok(command) => self.command(command),
                    Err(TryRecvError::Empty) => break,
                    // The app is closing
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            if let Ok((len, from)) = self.socket.recv_from(&mut buffer) {
                let received_at = clock::system_ms();
                let packet = buffer[..len].to_vec();
                if let Some(event) = self.receive(&packet, from, received_at) {
                    on_event(event);
                }
            }
            if let Some(event) = self.housekeeping() {
                on_event(event);
            }
        }
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Publish(version, shared) => {
                self.current = Some((version, shared));
                self.announce();
            }
            Command::AddExits(exits) => {
                if protocol::merge_exits(&mut self.exits, &exits, clock::now_ms()) {
                    self.announce();
                }
            }
            Command::SendRequest { target, minutes, enforce } => {
                if !self.enabled {
                    return;
                }
                let Some(group) = &self.group else { return };
                let packet = protocol::encode_signed(
                    &Message::Request {
                        group: group.id,
                        id: protocol::random_u64(),
                        from: self.device,
                        from_name: self.name.clone(),
                        target,
                        minutes: minutes.clamp(1, 180),
                        enforce,
                    },
                    &group.key,
                );
                // Broadcasts can get lost on Wi-Fi: send a few copies (receiver deduplicates by id)
                for _ in 0..3 {
                    self.send(&packet);
                }
            }
            Command::SetEnabled(enabled) => {
                self.enabled = enabled;
                self.announce();
            }
            Command::SetGroup(group) => {
                self.group = group;
                self.announce();
            }
            Command::Invite(code, role) => {
                self.pairing =
                    Pairing::Inviting { code, role, until: Instant::now() + CODE_VALID_FOR, answered: None };
            }
            Command::Join(code) => {
                let (state, spake) = protocol::joiner_start(&code);
                let id = protocol::random_u64();
                let hello = protocol::encode_pairing(&Message::PairHello {
                    pairing: id,
                    device: self.device,
                    name: self.name.clone(),
                    spake,
                });
                self.send(&hello);
                let now = Instant::now();
                self.pairing = Pairing::Joining { id, state, hello, until: now + JOIN_TIMEOUT, last_sent: now };
            }
            Command::CancelPairing => self.pairing = Pairing::None,
            Command::RefreshNetwork => {
                self.broadcast_refreshed = None;
                self.announce();
            }
        }
    }

    fn receive(&mut self, packet: &[u8], from: SocketAddr, received_at: u64) -> Option<Event> {
        let key = self.group.as_ref().map(|g| g.key);
        match protocol::decode(packet, key.as_ref())? {
            Message::State { group, device, name, version, shared, reply, sent_at, form, exits } => {
                let ours = self.group.as_ref().is_some_and(|g| g.id == group);
                if !ours || device == self.device {
                    return None;
                }
                self.known.insert(from, Instant::now());
                if let Some(sent_at) = sent_at
                    && self.enabled
                {
                    self.clocks.heard(device, sent_at, received_at);
                }
                if !reply {
                    self.reply_state(from);
                }
                if self.enabled {
                    // Kept here too, so they reach devices that only hear this one
                    protocol::merge_exits(&mut self.exits, &exits, clock::now_ms());
                }
                Some(Event::Remote { device, name, form, version, shared, exits })
            }
            Message::Request { group, id, from: sender, from_name, target, minutes, enforce } => {
                let ours = self.group.as_ref().is_some_and(|g| g.id == group);
                if !ours || !self.enabled || sender == self.device || target != self.device {
                    return None;
                }
                if self.seen_requests.contains(&id) {
                    return None;
                }
                self.seen_requests.push(id);
                if self.seen_requests.len() > 32 {
                    self.seen_requests.remove(0);
                }
                self.known.insert(from, Instant::now());
                Some(Event::Request { from: sender, from_name, minutes: minutes.clamp(1, 180), enforce })
            }
            Message::PairHello { pairing, device, name, spake } => {
                if device == self.device {
                    return None;
                }
                self.known.insert(from, Instant::now());
                let Pairing::Inviting { code, role, answered, .. } = &self.pairing else { return None };
                let role = *role;
                if let Some(a) = answered {
                    // The joiner didn't hear the answer: say it again. Any other device is
                    // ignored: a code can be tried only once.
                    if a.pairing == pairing {
                        let reply = a.reply.clone();
                        self.send_to(&reply, from);
                        self.send(&reply);
                    }
                    return None;
                }
                let group = self.group.clone()?;
                let answer = protocol::inviter_answer(code, &spake, &group)?;
                let reply = protocol::encode_pairing(&Message::PairReply {
                    pairing,
                    device: self.device,
                    name: self.name.clone(),
                    spake: answer.spake,
                    group: answer.group,
                    proof: answer.proof,
                    role: (role != Role::Own).then_some(role),
                });
                if let Pairing::Inviting { answered, .. } = &mut self.pairing {
                    *answered = Some(Answered {
                        pairing,
                        device,
                        name,
                        reply: reply.clone(),
                        expected_done: answer.expected_done,
                        at: Instant::now(),
                    });
                }
                self.send_to(&reply, from);
                self.send(&reply);
                None
            }
            reply @ Message::PairReply { .. } => {
                let Message::PairReply { pairing, device, ref name, role, .. } = reply else { return None };
                if !matches!(&self.pairing, Pairing::Joining { id, .. } if *id == pairing) {
                    return None;
                }
                self.known.insert(from, Instant::now());
                let Pairing::Joining { state, .. } = std::mem::replace(&mut self.pairing, Pairing::None) else {
                    return None;
                };
                match protocol::joiner_finish(state, &reply) {
                    Some((group, proof)) => {
                        let done = protocol::encode_pairing(&Message::PairDone { pairing, proof });
                        // Broadcasts can get lost: a few copies
                        for _ in 0..3 {
                            self.send_to(&done, from);
                            self.send(&done);
                        }
                        self.group = Some(group.clone());
                        self.enabled = true;
                        let peer_role = role.unwrap_or(Role::Own).inverse();
                        Some(Event::Paired { device, name: name.clone(), group: Some(group), role: peer_role })
                    }
                    None => Some(Event::PairingFailed("Wrong code. Check it and try again.")),
                }
            }
            Message::PairDone { pairing, proof } => {
                let Pairing::Inviting { role, answered: Some(a), .. } = &self.pairing else { return None };
                if a.pairing != pairing || !protocol::proofs_match(&proof, &a.expected_done) {
                    return None;
                }
                let event = Event::Paired { device: a.device, name: a.name.clone(), group: None, role: *role };
                self.pairing = Pairing::None;
                self.enabled = true;
                self.announce();
                Some(event)
            }
        }
    }

    /// Timeouts, resending, and the regular announcement
    fn housekeeping(&mut self) -> Option<Event> {
        let now = Instant::now();
        let mut event = None;
        match &mut self.pairing {
            Pairing::None => {}
            Pairing::Inviting { until, answered, .. } => {
                if answered.as_ref().is_some_and(|a| now - a.at > DONE_TIMEOUT) {
                    self.pairing = Pairing::None;
                    event = Some(Event::PairingFailed("The other device entered a different code."));
                } else if now > *until && answered.is_none() {
                    self.pairing = Pairing::None;
                    event = Some(Event::PairingFailed("The code has expired."));
                }
            }
            Pairing::Joining { hello, until, last_sent, .. } => {
                if now > *until {
                    self.pairing = Pairing::None;
                    event = Some(Event::PairingFailed(
                        "No device answered. Is it showing the code, on the same network?",
                    ));
                } else if now - *last_sent >= Duration::from_secs(1) {
                    *last_sent = now;
                    let hello = hello.clone();
                    self.send(&hello);
                }
            }
        }
        if self.last_announce.is_none_or(|t| now - t >= ANNOUNCE_EVERY) {
            self.announce();
            if self.enabled && self.group.is_some() {
                self.clocks.update();
            } else {
                self.clocks.clear();
            }
        }
        event
    }

    fn announce(&mut self) {
        self.last_announce = Some(Instant::now());
        if let Some(packet) = self.state_packet(false) {
            self.send(&packet);
        }
    }

    /// Answers another device's announcement with this one's activity, straight to it
    fn reply_state(&mut self, to: SocketAddr) {
        if let Some(packet) = self.state_packet(true) {
            self.send_to(&packet, to);
        }
    }

    fn state_packet(&self, reply: bool) -> Option<Vec<u8>> {
        let (Some(group), Some((version, shared)), true) = (&self.group, self.current, self.enabled) else {
            return None;
        };
        let message = Message::State {
            group: group.id,
            device: self.device,
            name: self.name.clone(),
            version,
            shared,
            reply,
            sent_at: Some(clock::system_ms()),
            form: Some(self.form),
            exits: self.exits.clone(),
        };
        Some(protocol::encode_signed(&message, &group.key))
    }

    fn send_to(&self, packet: &[u8], to: SocketAddr) {
        let _ = self.socket.send_to(packet, to);
    }

    /// To every local network, and straight to the devices heard from recently
    fn send(&mut self, packet: &[u8]) {
        self.known.retain(|_, seen| seen.elapsed() < KNOWN_FOR);
        for &address in self.known.keys() {
            let _ = self.socket.send_to(packet, address);
        }
        // Networks come and go (Wi-Fi reconnecting, VPN): look again from time to time
        if self.broadcast_refreshed.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            self.broadcast = net::broadcast_addresses();
            self.broadcast_refreshed = Some(Instant::now());
        }
        for address in &self.broadcast {
            let _ = self.socket.send_to(packet, SocketAddrV4::new(*address, PORT));
        }
    }
}
