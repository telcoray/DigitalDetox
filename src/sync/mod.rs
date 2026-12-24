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
//! sender: the pairing steps, and its own activity in reply to another device's.
//!
//! Your own devices share one group key. Someone else's device (partner, child, friend) is a
//! `Link` with a key of its own: it's told only what its role may see, and what it says never
//! reaches your other devices. Decisions (which activity wins, when to lock) are made on the UI thread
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
pub use protocol::{EXITS_PER_DAY, Exit, Form, Group, Link, Plan, Role, Shared, Version, exits_left, merge_exits, random_code};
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
    /// A paired device announced its activity. `version` and `exits` (the recent emergency exits
    /// it knows of) are only set for your own devices: nobody else's activity is followed.
    /// `in_use` too, unless it runs an older version.
    Remote {
        role: Role,
        device: u64,
        name: String,
        form: Option<Form>,
        version: Version,
        shared: Shared,
        exits: Vec<Exit>,
        in_use: Option<bool>,
    },
    /// A paired device suggested (`enforce = false`) or enforced (`enforce = true`) a detox on this device
    Request { from: u64, from_name: String, minutes: u32, enforce: bool },
    /// Pairing succeeded. `role` is what the other device is to this one. With `Own`, `group` is
    /// set on the device where the code was typed: it joins it. With any other role, `group` is
    /// the key of the new `Link`, on both devices.
    Paired { device: u64, name: String, group: Option<Group>, role: Role },
    PairingFailed(&'static str),
}

enum Command {
    Publish(Version, Shared),
    SetStatus(Shared),
    AddExits(Vec<Exit>),
    SetInUse(bool),
    SendRequest { target: u64, minutes: u32, enforce: bool },
    SetEnabled(bool),
    SetGroup(Option<Group>),
    SetLinks(Vec<Link>),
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
        links: Vec<Link>,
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
            links,
            enabled,
            current: None,
            status: Shared::Idle,
            pairing: Pairing::None,
            broadcast: Vec::new(),
            broadcast_refreshed: None,
            known: HashMap::new(),
            last_announce: None,
            clocks: clock::Clocks::default(),
            exits: Vec::new(),
            in_use: None,
            seen_requests: Vec::new(),
        };
        std::thread::spawn(move || worker.run(receiver, on_event));
        log!("[sync] listening on UDP port {PORT}");
        Ok(Self { commands })
    }

    pub fn publish(&self, version: Version, shared: Shared) {
        let _ = self.commands.send(Command::Publish(version, shared));
    }

    /// What this device is doing right now, even if it isn't shared (e.g. an enforced detox), for
    /// the people whose role lets them see it
    pub fn set_status(&self, status: Shared) {
        let _ = self.commands.send(Command::SetStatus(status));
    }

    /// Whether someone is using this device, for your own other ones
    pub fn set_in_use(&self, in_use: bool) {
        let _ = self.commands.send(Command::SetInUse(in_use));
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

    pub fn set_links(&self, links: Vec<Link>) {
        let _ = self.commands.send(Command::SetLinks(links));
    }

    /// Waits for a device to type `code`, then gives it `role` and a key: the group's for `Own`,
    /// a new one for anyone else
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
        // The key it will get. None if there's no group yet.
        offer: Option<Group>,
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
    // Other people's devices
    links: Vec<Link>,
    enabled: bool,
    current: Option<(Version, Shared)>,
    // What partners, children and parents are shown
    status: Shared,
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
    // Whether someone is using this device, once known
    in_use: Option<bool>,
    // Recently handled request IDs, so duplicate UDP copies are ignored
    seen_requests: Vec<u64>,
}

/// Which key a message came with
enum Channel {
    Group,
    Link(Link),
    /// Pairing messages have none
    Pairing,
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
            Command::SetStatus(status) => {
                if self.status != status {
                    self.status = status;
                    self.announce();
                }
            }
            Command::AddExits(exits) => {
                if protocol::merge_exits(&mut self.exits, &exits, clock::now_ms()) {
                    self.announce();
                }
            }
            Command::SetInUse(in_use) => {
                if self.in_use != Some(in_use) {
                    self.in_use = Some(in_use);
                    self.announce();
                }
            }
            Command::SendRequest { target, minutes, enforce } => {
                let Some(link) = self.links.iter().find(|l| l.peer == target) else { return };
                if !self.enabled || (enforce && link.role != Role::Child) {
                    return;
                }
                let group = &link.group;
                let packet = protocol::encode_signed(
                    &Message::Request {
                        group: group.id,
                        id: protocol::random_u64(),
                        from: self.device,
                        from_name: self.name.clone(),
                        target,
                        minutes: minutes.clamp(1, 180),
                        enforce,
                        sent_at: clock::system_ms(),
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
            Command::SetLinks(links) => {
                self.links = links;
                self.announce();
            }
            Command::Invite(code, role) => {
                let offer = if role == Role::Own { self.group.clone() } else { Some(Group::random()) };
                self.pairing =
                    Pairing::Inviting { code, role, offer, until: Instant::now() + CODE_VALID_FOR, answered: None };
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

    /// Reads a packet with whichever key it was signed with
    fn open(&self, packet: &[u8]) -> Option<(Channel, Message)> {
        if packet.first() == Some(&b'P') {
            return Some((Channel::Pairing, protocol::decode(packet, None)?));
        }
        if let Some(message) = self.group.as_ref().and_then(|g| protocol::decode(packet, Some(&g.key))) {
            return Some((Channel::Group, message));
        }
        self.links
            .iter()
            .find_map(|link| Some((Channel::Link(link.clone()), protocol::decode(packet, Some(&link.group.key))?)))
    }

    fn receive(&mut self, packet: &[u8], from: SocketAddr, received_at: u64) -> Option<Event> {
        let (channel, message) = self.open(packet)?;
        match message {
            Message::State { group, device, name, shared, reply, form, .. }
                if let Channel::Link(link) = &channel =>
            {
                if group != link.group.id || device != link.peer {
                    return None;
                }
                self.known.insert(from, Instant::now());
                if !reply {
                    self.send_to(&self.link_packet(link, true), from);
                }
                let role = link.role;
                Some(Event::Remote {
                    role,
                    device,
                    name,
                    form,
                    version: Version::default(),
                    shared,
                    exits: Vec::new(),
                    in_use: None,
                })
            }
            Message::State { group, device, name, version, shared, reply, sent_at, form, exits, in_use } => {
                let ours = self.group.as_ref().is_some_and(|g| g.id == group);
                // A device that was paired again as someone else's isn't one of yours any more
                if !ours || device == self.device || self.links.iter().any(|l| l.peer == device) {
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
                Some(Event::Remote { role: Role::Own, device, name, form, version, shared, exits, in_use })
            }
            Message::Request { group, id, from: sender, from_name, target, minutes, enforce, sent_at } => {
                let Channel::Link(link) = &channel else { return None };
                if group != link.group.id || sender != link.peer || target != self.device || !self.enabled {
                    return None;
                }
                if self.seen_requests.contains(&id) {
                    return None;
                }
                let allowed = if enforce {
                    link.role == Role::Parent
                } else {
                    matches!(link.role, Role::Partner | Role::Friend | Role::Parent)
                };
                if !allowed || sent_at.abs_diff(received_at) > protocol::REQUEST_VALID_FOR {
                    log!("[sync] ignored a request from {from_name} (role {:?}, sent at {sent_at})", link.role);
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
                let Pairing::Inviting { code, role, offer, answered, .. } = &self.pairing else { return None };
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
                let group = offer.clone()?;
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
                        self.enabled = true;
                        let peer_role = role.unwrap_or(Role::Own).inverse();
                        self.links.retain(|l| l.peer != device);
                        if peer_role == Role::Own {
                            self.group = Some(group.clone());
                        } else {
                            // Your own devices stay as they are
                            self.links.push(Link { peer: device, role: peer_role, group: group.clone() });
                        }
                        Some(Event::Paired { device, name: name.clone(), group: Some(group), role: peer_role })
                    }
                    None => Some(Event::PairingFailed("Wrong code. Check it and try again.")),
                }
            }
            Message::PairDone { pairing, proof } => {
                let Pairing::Inviting { role, offer, answered: Some(a), .. } = &self.pairing else { return None };
                if a.pairing != pairing || !protocol::proofs_match(&proof, &a.expected_done) {
                    return None;
                }
                let role = *role;
                let device = a.device;
                let group = if role == Role::Own { None } else { offer.clone() };
                let event = Event::Paired { device, name: a.name.clone(), group: group.clone(), role };
                self.links.retain(|l| l.peer != device);
                if let Some(group) = group {
                    self.links.push(Link { peer: device, role, group });
                }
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
        if self.enabled {
            for packet in self.links.iter().map(|link| self.link_packet(link, false)).collect::<Vec<_>>() {
                self.send(&packet);
            }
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
            in_use: self.in_use,
        };
        Some(protocol::encode_signed(&message, &group.key))
    }

    /// What someone else's device is told. A friend only learns that this one is on. The version
    /// is always the oldest possible, so an app that knows no roles doesn't follow it either.
    fn link_packet(&self, link: &Link, reply: bool) -> Vec<u8> {
        let visible = matches!(link.role, Role::Partner | Role::Child | Role::Parent);
        let message = Message::State {
            group: link.group.id,
            device: self.device,
            name: self.name.clone(),
            version: Version::default(),
            shared: if visible { self.status } else { Shared::Idle },
            reply,
            sent_at: Some(clock::system_ms()),
            form: Some(self.form),
            exits: Vec::new(),
            in_use: None,
        };
        protocol::encode_signed(&message, &link.group.key)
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

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: ([u8; 4], u16) = ([127, 0, 0, 1], 9);

    /// A worker that only sends to this PC's discard port
    fn worker(device: u64, group: Option<&Group>, links: Vec<Link>) -> Worker {
        Worker {
            socket: UdpSocket::bind("127.0.0.1:0").unwrap(),
            device,
            name: format!("device {device}"),
            form: Form::Desktop,
            group: group.cloned(),
            links,
            enabled: true,
            current: Some((Version { time: device, device }, Shared::Idle)),
            status: Shared::Idle,
            pairing: Pairing::None,
            broadcast: Vec::new(),
            broadcast_refreshed: Some(Instant::now()),
            known: HashMap::new(),
            last_announce: None,
            clocks: clock::Clocks::default(),
            exits: Vec::new(),
            in_use: None,
            seen_requests: Vec::new(),
        }
    }

    fn hear(worker: &mut Worker, packet: &[u8]) -> Option<Event> {
        worker.receive(packet, FROM.into(), clock::system_ms())
    }

    /// Runs the whole pairing exchange, `inviter` giving `role` to `joiner`
    fn pair(inviter: &mut Worker, joiner: &mut Worker, role: Role) -> (Event, Event) {
        inviter.command(Command::Invite("123456".into(), role));
        joiner.command(Command::Join("123456".into()));
        let Pairing::Joining { hello, .. } = &joiner.pairing else { panic!() };
        let hello = hello.clone();
        assert!(hear(inviter, &hello).is_none());
        let Pairing::Inviting { answered: Some(answered), .. } = &inviter.pairing else { panic!() };
        let (pairing, reply, proof) = (answered.pairing, answered.reply.clone(), answered.expected_done.clone());
        let joined = hear(joiner, &reply).unwrap();
        let invited = hear(inviter, &protocol::encode_pairing(&Message::PairDone { pairing, proof })).unwrap();
        (invited, joined)
    }

    fn request(link: &Link, from: u64, target: u64, enforce: bool, sent_at: u64) -> Vec<u8> {
        let message = Message::Request {
            group: link.group.id,
            id: protocol::random_u64(),
            from,
            from_name: "Someone".into(),
            target,
            minutes: 15,
            enforce,
            sent_at,
        };
        protocol::encode_signed(&message, &link.group.key)
    }

    #[test]
    fn a_friend_never_reaches_your_other_devices() {
        let mine = Group::random();
        let friends = Group::random();
        let (mut pc, mut laptop) = (worker(1, Some(&mine), vec![]), worker(2, Some(&mine), vec![]));
        let mut friend = worker(3, Some(&friends), vec![]);
        let (invited, joined) = pair(&mut pc, &mut friend, Role::Friend);
        assert!(matches!(invited, Event::Paired { device: 3, role: Role::Friend, group: Some(_), .. }));
        assert!(matches!(joined, Event::Paired { device: 1, role: Role::Friend, group: Some(_), .. }));
        // Both keep their own devices
        assert_eq!(pc.group, Some(mine.clone()));
        assert_eq!(friend.group, Some(friends));

        // The friend starts a detox, and has used an emergency exit
        friend.current = Some((Version { time: 100, device: 3 }, Shared::Detox { ends_at: 999 }));
        friend.status = Shared::Detox { ends_at: 999 };
        friend.exits = vec![Exit { at: clock::now_ms(), device: 3 }];
        friend.command(Command::SetInUse(true));
        let shared = friend.state_packet(false).unwrap();
        let told = friend.link_packet(&friend.links[0], false);
        for packet in [&shared, &told] {
            assert!(hear(&mut laptop, packet).is_none());
        }
        assert!(hear(&mut pc, &shared).is_none());
        // The PC learns that the friend is on, and nothing else
        let Some(Event::Remote { role, version, shared, exits, in_use, .. }) = hear(&mut pc, &told) else { panic!() };
        assert_eq!((role, version, shared), (Role::Friend, Version::default(), Shared::Idle));
        assert_eq!(in_use, None);
        assert!(exits.is_empty() && pc.exits.is_empty());
        // Nor does the friend hear the laptop
        assert!(hear(&mut friend, &laptop.state_packet(false).unwrap()).is_none());
    }

    #[test]
    fn your_own_devices_still_share_everything() {
        let mine = Group::random();
        let (mut pc, mut phone) = (worker(1, Some(&mine), vec![]), worker(2, None, vec![]));
        let (invited, joined) = pair(&mut pc, &mut phone, Role::Own);
        assert!(matches!(invited, Event::Paired { role: Role::Own, group: None, .. }));
        assert!(matches!(joined, Event::Paired { role: Role::Own, group: Some(_), .. }));
        assert_eq!(phone.group, Some(mine));
        assert!(pc.links.is_empty() && phone.links.is_empty());
        let detox = (Version { time: 100, device: 2 }, Shared::Detox { ends_at: 999 });
        phone.current = Some(detox);
        phone.exits = vec![Exit { at: clock::now_ms(), device: 2 }];
        phone.command(Command::SetInUse(false));
        let Some(Event::Remote { role: Role::Own, version, shared, exits, in_use: Some(false), .. }) =
            hear(&mut pc, &phone.state_packet(false).unwrap())
        else {
            panic!()
        };
        assert_eq!((version, shared), detox);
        assert_eq!(exits, phone.exits);
    }

    #[test]
    fn only_a_parent_can_enforce_and_sees_the_result() {
        let (mut parent, mut child) = (worker(1, None, vec![]), worker(2, None, vec![]));
        pair(&mut parent, &mut child, Role::Child);
        assert_eq!((parent.links[0].role, child.links[0].role), (Role::Child, Role::Parent));
        let now = clock::system_ms();
        let link = child.links[0].clone();
        let enforced = request(&link, 1, 2, true, now);
        assert!(matches!(hear(&mut child, &enforced), Some(Event::Request { from: 1, enforce: true, .. })));
        // The other copies of the same request
        assert!(hear(&mut child, &enforced).is_none());
        child.command(Command::SetStatus(Shared::Detox { ends_at: 999 }));
        let told = child.link_packet(&child.links[0], false);
        assert!(matches!(
            hear(&mut parent, &told),
            Some(Event::Remote { role: Role::Child, shared: Shared::Detox { ends_at: 999 }, .. })
        ));
        // Never the other way round
        assert!(hear(&mut parent, &request(&link, 2, 1, true, now)).is_none());

        // A partner can suggest, not enforce
        let (mut a, mut b) = (worker(1, None, vec![]), worker(2, None, vec![]));
        pair(&mut a, &mut b, Role::Partner);
        let link = b.links[0].clone();
        assert!(hear(&mut b, &request(&link, 1, 2, true, now)).is_none());
        assert!(matches!(hear(&mut b, &request(&link, 1, 2, false, now)), Some(Event::Request { enforce: false, .. })));
    }

    #[test]
    fn a_recorded_request_cant_be_sent_again_later() {
        let link = Link { peer: 1, role: Role::Parent, group: Group::random() };
        let recorded = request(&link, 1, 2, true, clock::system_ms() - protocol::REQUEST_VALID_FOR - 1000);
        // Just started, so it has seen no request yet
        let mut child = worker(2, None, vec![link]);
        assert!(hear(&mut child, &recorded).is_none());
    }

    #[test]
    fn a_device_paired_again_as_someone_elses_is_no_longer_yours() {
        let mine = Group::random();
        let (mut pc, mut tablet) = (worker(1, Some(&mine), vec![]), worker(2, Some(&mine), vec![]));
        assert!(hear(&mut pc, &tablet.state_packet(false).unwrap()).is_some());
        pair(&mut pc, &mut tablet, Role::Child);
        assert!(hear(&mut pc, &tablet.state_packet(false).unwrap()).is_none());
        // And back
        pair(&mut pc, &mut tablet, Role::Own);
        assert!(pc.links.is_empty() && tablet.links.is_empty());
        assert!(hear(&mut pc, &tablet.state_packet(false).unwrap()).is_some());
    }
}
