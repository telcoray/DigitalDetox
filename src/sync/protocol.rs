//! What paired devices say to each other, and how it's protected.
//!
//! Everything travels as UDP broadcasts on the local network, so devices find each other
//! without knowing their addresses. Every message is JSON with a one-byte prefix:
//! - `S`: the shared activity, signed with the group key (HMAC-SHA256). Devices that aren't
//!   paired can't read anything useful from it, nor forge one to lock your screen.
//! - `P`: pairing. The 6-digit code is never sent: both sides run SPAKE2 with it, which gives
//!   them the same secret key only if they typed the same code, and an eavesdropper can't try
//!   codes offline. The inviter then sends the group key encrypted with that secret.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};

type HmacSha256 = Hmac<Sha256>;

/// UDP port used by Digital Detox on the local network
pub const PORT: u16 = 47821;
const TAG_LEN: usize = 32;

const ID_INVITER: &[u8] = b"digital-detox inviter";
const ID_JOINER: &[u8] = b"digital-detox joiner";

/// The activity shared by paired devices. Times are Unix times in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shared {
    Idle,
    Detox { ends_at: u64 },
    Pomodoro {
        start: u64,
        // Set while paused. Optional, so older versions still read the message.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paused_at: Option<u64>,
        // Paused because none of your devices was in use: the first one used again resumes it.
        // Older versions leave it out, and keep it paused until someone clicks Resume.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        away: bool,
        // Chosen on the device that started it. Older versions leave it out (and ignore it):
        // then it's the usual 25/5/15 with 4 rounds.
        #[serde(default)]
        plan: Plan,
    },
}

/// The lengths of a Pomodoro, in minutes, and its rounds
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub work: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// Work rounds per cycle: the break after the last one is the long one
    pub rounds: u32,
    /// Stops by itself after this many rounds (and their breaks); 0 = until stopped
    pub total: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Self { work: 25, short_break: 5, long_break: 15, rounds: 4, total: 0 }
    }
}

impl Plan {
    pub const MAX_WORK: u32 = 180;
    pub const MAX_BREAK: u32 = 120;
    pub const MAX_ROUNDS: u32 = 8;
    pub const MAX_TOTAL: u32 = 50;

    /// Within the limits the app offers, whatever a message said
    pub fn sane(self) -> Self {
        Self {
            work: self.work.clamp(1, Self::MAX_WORK),
            short_break: self.short_break.clamp(1, Self::MAX_BREAK),
            long_break: self.long_break.clamp(1, Self::MAX_BREAK),
            rounds: self.rounds.clamp(1, Self::MAX_ROUNDS),
            total: self.total.min(Self::MAX_TOTAL),
        }
    }
}

/// Relationship with a paired device: determines sync permissions and status visibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Another device of your own: full two-way sync of Detox, Pomodoro and emergency exits.
    #[default]
    Own,
    /// Sees break/focus status; can suggest a detox (Accept / Later).
    Partner,
    /// Sees break/focus status; you can enforce a detox on this device.
    Child,
    /// Stored on the child's device for the inviter who picked `Child`: can enforce a detox here.
    Parent,
    /// Status stays private; can suggest a detox (Accept / Later).
    Friend,
    /// Unknown role from a future version: treated safely with no automatic sync or enforce.
    #[serde(other)]
    Other,
}

impl Role {
    /// The role the joining device stores for the inviter when the inviter chose `self`.
    pub fn inverse(self) -> Self {
        match self {
            Self::Child => Self::Parent,
            Self::Parent => Self::Child,
            other => other,
        }
    }
}

/// What kind of device it is, for its icon in the list of paired devices
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Desktop,
    Laptop,
    Tablet,
    Phone,
    /// A kind added by a later version: read without failing, shown without an icon
    #[serde(other)]
    Other,
}

/// How many emergency exits all paired devices together allow each day (which starts at 5:00)
pub const EXITS_PER_DAY: usize = 7;
/// Exits older than this are forgotten: they can't belong to today any more
const KEEP_EXITS_FOR: u64 = 48 * 60 * 60 * 1000;
/// At most this many are kept and sent, so a message stays small whatever it says
const MAX_EXITS: usize = 32;

/// An emergency exit used on one of the paired devices. Every announcement carries the recent
/// ones each device knows of, so the daily limit counts them all, including ones heard second hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Exit {
    /// When, in the paired devices' agreed time (Unix milliseconds)
    pub at: u64,
    pub device: u64,
}

/// Adds the exits in `new` that `known` doesn't have yet, and forgets old ones (`now` is the
/// agreed time). Kept sorted, oldest first. Returns true if `known` changed.
pub fn merge_exits(known: &mut Vec<Exit>, new: &[Exit], now: u64) -> bool {
    let before = known.clone();
    known.extend_from_slice(new);
    known.sort_unstable();
    known.dedup();
    let oldest = now.saturating_sub(KEEP_EXITS_FOR);
    known.retain(|e| e.at >= oldest);
    if known.len() > MAX_EXITS {
        known.drain(..known.len() - MAX_EXITS);
    }
    *known != before
}

/// How many of the daily exits are left, counting those used since `day_start`
pub fn exits_left(known: &[Exit], day_start: u64) -> usize {
    EXITS_PER_DAY.saturating_sub(known.iter().filter(|e| e.at >= day_start).count())
}

/// When a change was made and by which device: on every device the most recent change wins
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Version {
    pub time: u64,
    pub device: u64,
}

/// A secret shared by paired devices: one for all of your own, and a separate one for each
/// device of someone else (see `Link`)
#[derive(Clone, PartialEq)]
pub struct Group {
    pub id: u64,
    pub key: [u8; 32],
}

// Never print the key, not even in the log
impl std::fmt::Debug for Group {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Group({:016x})", self.id)
    }
}

impl Group {
    pub fn random() -> Self {
        let mut key = [0u8; 32];
        fill_random(&mut key);
        Self { id: random_u64(), key }
    }
}

/// Someone else's device paired with this one (any role but `Own`). It has its own key, never
/// your own devices' one: they don't hear it, and it can't hear or be mistaken for one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub peer: u64,
    pub role: Role,
    pub group: Group,
}

/// A request older than this (or this far in the future) is ignored, so one recorded on the
/// network can't be sent again later
pub const REQUEST_VALID_FOR: u64 = 2 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// Sent every few seconds and on every change. A device that hears one answers straight
    /// to the sender with its own (`reply`), see `Worker::receive`.
    State {
        group: u64,
        device: u64,
        name: String,
        version: Version,
        shared: Shared,
        #[serde(default)]
        reply: bool,
        /// The sender's own clock when it sent this, see clock.rs. Older versions leave it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sent_at: Option<u64>,
        /// What kind of device the sender is. Older versions leave it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        form: Option<Form>,
        /// The recent emergency exits the sender knows of. Older versions leave it out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        exits: Vec<Exit>,
        /// Whether someone is using the sender (not locked, screen on). Older versions, and
        /// messages to other people's devices, leave it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        in_use: Option<bool>,
    },
    /// A targeted detox suggestion (`enforce = false`) or enforcement (`enforce = true`) sent
    /// to someone else's device, signed with the key of their `Link`.
    Request {
        group: u64,
        id: u64,
        from: u64,
        from_name: String,
        target: u64,
        minutes: u32,
        #[serde(default)]
        enforce: bool,
        /// The sender's own clock. 2.15.0 leaves it out: its requests are refused as too old.
        #[serde(default)]
        sent_at: u64,
    },
    /// Pairing, step 1 (the device where the code was typed): its half of the key exchange
    PairHello { pairing: u64, device: u64, name: String, spake: Vec<u8> },
    /// Step 2 (the device showing the code): its half, and the group encrypted with the new key
    PairReply {
        pairing: u64,
        device: u64,
        name: String,
        spake: Vec<u8>,
        group: Vec<u8>,
        proof: Vec<u8>,
        /// Role the inviter chose for the joining device. Older versions leave it out (`Own`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<Role>,
    },
    /// Step 3: proof that the code was right, so the inviter can add the device to its list
    PairDone { pairing: u64, proof: Vec<u8> },
}

pub fn encode_signed(message: &Message, key: &[u8; 32]) -> Vec<u8> {
    let mut packet = vec![b'S'];
    packet.extend(serde_json::to_vec(message).unwrap_or_default());
    let tag = mac(key, &[&packet]);
    packet.extend(tag);
    packet
}

pub fn encode_pairing(message: &Message) -> Vec<u8> {
    let mut packet = vec![b'P'];
    packet.extend(serde_json::to_vec(message).unwrap_or_default());
    packet
}

/// Reads a packet. Signed ones are only accepted with a valid signature for `key`.
pub fn decode(packet: &[u8], key: Option<&[u8; 32]>) -> Option<Message> {
    match packet.first()? {
        b'S' => {
            let key = key?;
            let body = packet.len().checked_sub(TAG_LEN)?;
            let (signed, tag) = packet.split_at(body);
            let mut check = HmacSha256::new_from_slice(key).ok()?;
            check.update(signed);
            check.verify_slice(tag).ok()?;
            let message: Message = serde_json::from_slice(&signed[1..]).ok()?;
            matches!(message, Message::State { .. } | Message::Request { .. }).then_some(message)
        }
        b'P' => {
            let message: Message = serde_json::from_slice(&packet[1..]).ok()?;
            (!matches!(message, Message::State { .. } | Message::Request { .. })).then_some(message)
        }
        _ => None,
    }
}

/// The device where the code is typed starts the exchange
pub fn joiner_start(code: &str) -> (Spake2<Ed25519Group>, Vec<u8>) {
    Spake2::<Ed25519Group>::start_b(&Password::new(code), &Identity::new(ID_INVITER), &Identity::new(ID_JOINER))
}

/// The inviter's answer to a PairHello
pub struct Answer {
    pub spake: Vec<u8>,
    pub group: Vec<u8>,
    pub proof: Vec<u8>,
    /// What the joiner's PairDone must contain if it had the same code
    pub expected_done: Vec<u8>,
}

/// The device showing the code answers the joiner, sending `group` encrypted
pub fn inviter_answer(code: &str, joiner_spake: &[u8], group: &Group) -> Option<Answer> {
    let (state, spake) =
        Spake2::<Ed25519Group>::start_a(&Password::new(code), &Identity::new(ID_INVITER), &Identity::new(ID_JOINER));
    let secret = state.finish(joiner_spake).ok()?;
    let encrypted = xor_group(&secret, group);
    Some(Answer {
        spake,
        proof: mac(&secret, &[b"inviter", &encrypted]),
        group: encrypted,
        expected_done: mac(&secret, &[b"joiner"]),
    })
}

/// The joiner checks the answer: with the wrong code, the proof doesn't match.
/// Returns the group and the proof for PairDone.
pub fn joiner_finish(state: Spake2<Ed25519Group>, reply: &Message) -> Option<(Group, Vec<u8>)> {
    let Message::PairReply { spake, group, proof, .. } = reply else { return None };
    let secret = state.finish(spake).ok()?;
    let mut check = HmacSha256::new_from_slice(&secret).ok()?;
    check.update(b"inviter");
    check.update(group);
    check.verify_slice(proof).ok()?;
    let group = unxor_group(&secret, group)?;
    Some((group, mac(&secret, &[b"joiner"])))
}

/// Constant-time comparison of two proofs
pub fn proofs_match(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn mac(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().to_vec()
}

/// The group id and key, XORed with pads derived from the exchanged secret (used only once)
fn xor_group(secret: &[u8], group: &Group) -> Vec<u8> {
    let mut plain = group.id.to_le_bytes().to_vec();
    plain.extend(group.key);
    let mut pad = mac(secret, &[b"group pad 1"]);
    pad.extend(mac(secret, &[b"group pad 2"]));
    plain.iter().zip(pad).map(|(p, k)| p ^ k).collect()
}

fn unxor_group(secret: &[u8], encrypted: &[u8]) -> Option<Group> {
    if encrypted.len() != 40 {
        return None;
    }
    let mut pad = mac(secret, &[b"group pad 1"]);
    pad.extend(mac(secret, &[b"group pad 2"]));
    let plain: Vec<u8> = encrypted.iter().zip(pad).map(|(c, k)| c ^ k).collect();
    Some(Group { id: u64::from_le_bytes(plain[..8].try_into().ok()?), key: plain[8..].try_into().ok()? })
}

pub fn fill_random(buffer: &mut [u8]) {
    if let Err(e) = getrandom::getrandom(buffer) {
        // Windows' random generator doesn't fail in practice
        panic!("no random numbers available: {e}");
    }
}

pub fn random_u64() -> u64 {
    let mut bytes = [0u8; 8];
    fill_random(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// A 6-digit pairing code, e.g. "048213"
pub fn random_code() -> String {
    format!("{:06}", random_u64() % 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_message() -> Message {
        Message::State {
            group: 7,
            device: 1,
            name: "PC".into(),
            version: Version { time: 10, device: 1 },
            shared: Shared::Pomodoro { start: 123, paused_at: Some(456), away: true, plan: Plan { work: 50, ..Plan::default() } },
            reply: false,
            sent_at: Some(1000),
            form: Some(Form::Laptop),
            exits: vec![Exit { at: 900, device: 2 }],
            in_use: Some(false),
        }
    }

    #[test]
    fn device_kinds_are_optional_and_unknown_ones_are_tolerated() {
        let json = r#"{"type":"state","group":7,"device":1,"name":"PC","version":{"time":10,"device":1},"shared":{"kind":"idle"}}"#;
        let Ok(Message::State { form, in_use, .. }) = serde_json::from_str(json) else { panic!() };
        assert_eq!((form, in_use), (None, None));
        let json = json.replace(r#""name""#, r#""form":"watch","name""#);
        let Ok(Message::State { form, .. }) = serde_json::from_str(&json) else { panic!() };
        assert_eq!(form, Some(Form::Other));
    }

    #[test]
    fn signed_messages_need_the_right_key() {
        let key = [1u8; 32];
        let packet = encode_signed(&state_message(), &key);
        assert_eq!(decode(&packet, Some(&key)), Some(state_message()));
        assert_eq!(decode(&packet, Some(&[2u8; 32])), None);
        assert_eq!(decode(&packet, None), None);
        let mut tampered = packet.clone();
        tampered[5] ^= 1;
        assert_eq!(decode(&tampered, Some(&key)), None);
        // A state message can't sneak in unsigned
        assert_eq!(decode(&encode_pairing(&state_message()), Some(&key)), None);
    }

    fn pair(inviter_code: &str, joiner_code: &str) -> Option<Group> {
        let group = Group::random();
        let (joiner, hello) = joiner_start(joiner_code);
        let answer = inviter_answer(inviter_code, &hello, &group)?;
        let reply = Message::PairReply {
            pairing: 1,
            device: 2,
            name: "Laptop".into(),
            spake: answer.spake,
            group: answer.group,
            proof: answer.proof,
            role: None,
        };
        let (received, done) = joiner_finish(joiner, &reply)?;
        assert!(proofs_match(&done, &answer.expected_done));
        assert_eq!(received, group);
        Some(received)
    }

    #[test]
    fn pairing_works_only_with_the_same_code() {
        assert!(pair("123456", "123456").is_some());
        assert!(pair("123456", "123457").is_none());
    }

    #[test]
    fn a_pomodoro_from_an_older_version_has_the_usual_plan() {
        let old: Shared = serde_json::from_str(r#"{"kind":"pomodoro","start":5}"#).unwrap();
        assert_eq!(old, Shared::Pomodoro { start: 5, paused_at: None, away: false, plan: Plan::default() });
        let half: Shared = serde_json::from_str(r#"{"kind":"pomodoro","start":5,"plan":{"work":50}}"#).unwrap();
        assert_eq!(half, Shared::Pomodoro { start: 5, paused_at: None, away: false, plan: Plan { work: 50, ..Plan::default() } });
    }

    #[test]
    fn exits_are_optional() {
        let json = r#"{"type":"state","group":7,"device":1,"name":"PC","version":{"time":10,"device":1},"shared":{"kind":"idle"}}"#;
        let Ok(Message::State { exits, .. }) = serde_json::from_str(json) else { panic!() };
        assert!(exits.is_empty());
    }

    #[test]
    fn exits_merge_once_and_old_ones_are_forgotten() {
        let day = 24 * 60 * 60 * 1000;
        let now = 10 * day;
        let mut known = vec![Exit { at: now - 1000, device: 1 }];
        assert!(merge_exits(&mut known, &[Exit { at: now - 500, device: 2 }, Exit { at: now - 1000, device: 1 }], now));
        assert_eq!(known.len(), 2);
        // Heard again (e.g. relayed by a third device): nothing new
        assert!(!merge_exits(&mut known, &[Exit { at: now - 500, device: 2 }], now));
        // Three days old: dropped at once
        assert!(!merge_exits(&mut known, &[Exit { at: now - 3 * day, device: 3 }], now));
        assert_eq!(known.len(), 2);
        // A flood is cut to the most recent ones
        let flood: Vec<Exit> = (0..100).map(|i| Exit { at: now - i, device: 9 }).collect();
        merge_exits(&mut known, &flood, now);
        assert_eq!(known.len(), MAX_EXITS);
        assert_eq!(known.last(), Some(&Exit { at: now, device: 9 }));
    }

    #[test]
    fn only_todays_exits_count() {
        let start = 1_000_000;
        let mut known: Vec<Exit> = (0..3).map(|i| Exit { at: start - 1 - i, device: 1 }).collect();
        assert_eq!(exits_left(&known, start), EXITS_PER_DAY);
        known.extend((0..5).map(|i| Exit { at: start + i, device: i }));
        assert_eq!(exits_left(&known, start), EXITS_PER_DAY - 5);
        known.extend((0..5).map(|i| Exit { at: start + 10 + i, device: 1 }));
        assert_eq!(exits_left(&known, start), 0);
    }

    #[test]
    fn versions_order_by_time_then_device() {
        assert!(Version { time: 2, device: 1 } > Version { time: 1, device: 9 });
        assert!(Version { time: 2, device: 2 } > Version { time: 2, device: 1 });
    }

    #[test]
    fn roles_invert_and_tolerate_unknown() {
        assert_eq!(Role::Own.inverse(), Role::Own);
        assert_eq!(Role::Partner.inverse(), Role::Partner);
        assert_eq!(Role::Child.inverse(), Role::Parent);
        assert_eq!(Role::Parent.inverse(), Role::Child);
        assert_eq!(Role::Friend.inverse(), Role::Friend);
        let future: Role = serde_json::from_str(r#""manager""#).unwrap();
        assert_eq!(future, Role::Other);
    }

    #[test]
    fn signed_requests_round_trip_and_require_key() {
        let group = Group::random();
        let req = Message::Request {
            group: group.id,
            id: 42,
            from: 1,
            from_name: "Desktop".into(),
            target: 2,
            minutes: 15,
            enforce: false,
            sent_at: 1000,
        };
        let packet = encode_signed(&req, &group.key);
        assert_eq!(decode(&packet, Some(&group.key)), Some(req));
        let wrong = Group::random();
        assert_eq!(decode(&packet, Some(&wrong.key)), None);
        assert_eq!(decode(&packet, None), None);
    }
}
