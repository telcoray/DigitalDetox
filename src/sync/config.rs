//! What this device remembers about syncing, in %LOCALAPPDATA%\DigitalDetox\sync.json.
//! The group key is encrypted with DPAPI, so only this Windows account can read it back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData};

use super::protocol::{self, Form, Group, Link, Role};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub id: u64,
    pub name: String,
    /// Not known until it's heard from with a version that sends it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    /// Relationship with this peer (defaults to `Own` for existing paired devices)
    #[serde(default)]
    pub role: Role,
    /// Someone else's device has a key of its own, see `Link` (encrypted like the group's)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link_key: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// Random id of this device, created the first time
    pub device: u64,
    /// "Sync with paired devices"
    pub enabled: bool,
    group_id: Option<u64>,
    /// The group key encrypted with DPAPI, in hex
    group_key: Option<String>,
    /// The other devices seen in the group, for the list in the Sync tab
    pub peers: Vec<Peer>,
    /// Names given here to other devices, by id. Never sent; kept when a device is paired again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    nicknames: BTreeMap<u64, String>,
    /// Set by `load` if the devices have to be paired again, see `drop_shared_group`
    #[serde(skip)]
    pub pair_again: bool,
}

/// Longer nicknames are cut
const MAX_NICKNAME: usize = 30;

impl Config {
    pub fn load() -> Self {
        let mut config: Config = std::fs::read(path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if config.device == 0 {
            config.device = protocol::random_u64();
            config.save();
        }
        if config.drop_shared_group() {
            log!("[sync] a device of someone else had this group's key (2.15.0): unpaired");
            config.save();
        }
        config
    }

    /// 2.15.0 gave other people's devices the key of your own ones, which then took them for
    /// yours too. That key can't be taken back, so leave the group: everything is paired again.
    fn drop_shared_group(&mut self) -> bool {
        if !self.peers.iter().any(|p| p.role != Role::Own && p.link_id.is_none()) {
            return false;
        }
        self.group_id = None;
        self.group_key = None;
        self.peers.retain(|p| p.link_id.is_some());
        self.enabled = !self.peers.is_empty();
        self.pair_again = true;
        true
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(crate::log::data_dir());
        if let Ok(json) = serde_json::to_vec_pretty(self)
            && let Err(e) = std::fs::write(path(), json)
        {
            log!("[sync] couldn't save the settings: {e}");
        }
    }

    pub fn group(&self) -> Option<Group> {
        let id = self.group_id?;
        let encrypted = from_hex(self.group_key.as_deref()?)?;
        let key = unprotect(&encrypted)?.try_into().ok()?;
        Some(Group { id, key })
    }

    /// Other people's devices, with their keys
    pub fn links(&self) -> Vec<Link> {
        self.peers
            .iter()
            .filter_map(|p| {
                let key = unprotect(&from_hex(p.link_key.as_deref()?)?)?.try_into().ok()?;
                Some(Link { peer: p.id, role: p.role, group: Group { id: p.link_id?, key } })
            })
            .collect()
    }

    /// Adds someone else's device. One with the same name and role that isn't `online` is the
    /// same device reinstalled: replaced.
    pub fn add_link(&mut self, link: &Link, name: &str, online: impl Fn(u64) -> bool) {
        self.peers.retain(|p| {
            p.id != link.peer && (p.link_id.is_none() || p.name != name || p.role != link.role || online(p.id))
        });
        self.peers.push(Peer {
            id: link.peer,
            name: name.to_owned(),
            form: None,
            role: link.role,
            link_id: Some(link.group.id),
            link_key: protect(&link.group.key).map(|bytes| to_hex(&bytes)),
        });
    }

    /// Adds one of your own devices, which may have been someone else's until now
    pub fn add_own(&mut self, id: u64, name: &str, online: impl Fn(u64) -> bool) {
        self.peers.retain(|p| p.id != id || p.link_id.is_none());
        self.remember_peer(id, name, None, online);
    }

    /// The name given to it here, or else the one it says it has
    pub fn display_name<'a>(&'a self, id: u64, name: &'a str) -> &'a str {
        self.nicknames.get(&id).map_or(name, String::as_str)
    }

    /// An empty `nickname` goes back to the device's own name
    pub fn set_nickname(&mut self, id: u64, nickname: &str) {
        let nickname: String = nickname.trim().chars().take(MAX_NICKNAME).collect();
        if nickname.is_empty() {
            self.nicknames.remove(&id);
        } else {
            self.nicknames.insert(id, nickname);
        }
    }

    /// For the list: your own devices, then partners, parents and children, friends
    pub fn sorted_peers(&self) -> Vec<&Peer> {
        let mut peers: Vec<&Peer> = self.peers.iter().collect();
        peers.sort_by_key(|p| match p.role {
            Role::Own => 0,
            Role::Partner => 1,
            Role::Parent | Role::Child => 2,
            Role::Friend => 3,
            Role::Other => 4,
        });
        peers
    }

    pub fn is_paired(&self) -> bool {
        self.group_id.is_some() || !self.peers.is_empty()
    }

    /// Forgets every paired device, yours and other people's
    pub fn unpair(&mut self) {
        self.set_group(None);
        self.peers.clear();
        self.nicknames.clear();
        self.enabled = false;
    }

    /// Other people's devices stay
    pub fn set_group(&mut self, group: Option<&Group>) {
        self.group_id = group.map(|g| g.id);
        self.group_key = group.and_then(|g| protect(&g.key)).map(|bytes| to_hex(&bytes));
        self.peers.retain(|p| p.link_id.is_some());
    }

    /// Adds the device to the list, or updates its name and kind (`form`, kept if the message
    /// didn't say). Returns true if anything changed.
    ///
    /// A device that's reinstalled comes back with a new id but the same name: other entries
    /// with that name that aren't `online` are dropped, so the old one doesn't stay "offline"
    /// forever. Two devices with the same name that are both on keep their own entries.
    pub fn remember_peer(&mut self, id: u64, name: &str, form: Option<Form>, online: impl Fn(u64) -> bool) -> bool {
        let before = self.peers.len();
        let link = self.peers.iter().any(|p| p.id == id && p.link_id.is_some());
        self.peers.retain(|p| link || p.id == id || p.link_id.is_some() || p.name != name || online(p.id));
        let mut changed = self.peers.len() != before;
        match self.peers.iter_mut().find(|p| p.id == id) {
            Some(peer) => {
                if peer.name != name {
                    peer.name = name.to_owned();
                    changed = true;
                }
                if form.is_some() && peer.form != form {
                    peer.form = form;
                    changed = true;
                }
            }
            None => {
                self.peers.push(Peer { id, name: name.to_owned(), form, role: Role::Own, link_id: None, link_key: None });
                changed = true;
            }
        }
        changed
    }
}

fn path() -> std::path::PathBuf {
    crate::log::data_dir().join("sync.json")
}

fn protect(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, true)
}

fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, false)
}

fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let result = unsafe {
        if protect {
            CryptProtectData(&input, None, None, None, None, 0, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, 0, &mut output)
        }
    };
    if result.is_err() {
        log!("[sync] DPAPI failed: {result:?}");
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
    }
    Some(bytes)
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_key_survives_a_round_trip() {
        let group = Group::random();
        let mut config = Config::default();
        config.set_group(Some(&group));
        assert_ne!(config.group_key.as_deref(), Some(to_hex(&group.key).as_str()));
        assert_eq!(config.group(), Some(group));
    }

    #[test]
    fn a_reinstalled_device_replaces_its_old_entry() {
        let mut config = Config::default();
        let never = |_| false;
        assert!(config.remember_peer(1, "Phone", None, never));
        assert!(config.remember_peer(2, "Laptop", None, never));
        assert!(!config.remember_peer(1, "Phone", None, never));
        // Same name, new id, the old one silent: replaced
        assert!(config.remember_peer(3, "Phone", None, never));
        let ids: Vec<u64> = config.peers.iter().map(|p| p.id).collect();
        assert_eq!(ids, [2, 3]);
        // Two devices with the same name, both on: both kept
        assert!(config.remember_peer(4, "Phone", None, |id| id == 3));
        assert_eq!(config.peers.len(), 3);
    }

    #[test]
    fn the_kind_of_device_is_learned_and_kept() {
        let mut config = Config::default();
        let never = |_| false;
        assert!(config.remember_peer(1, "PC", None, never));
        assert!(config.remember_peer(1, "PC", Some(Form::Desktop), never));
        assert!(!config.remember_peer(1, "PC", Some(Form::Desktop), never));
        // A message without it (an older version) doesn't forget it
        assert!(!config.remember_peer(1, "PC", None, never));
        assert_eq!(config.peers[0].form, Some(Form::Desktop));
    }

    #[test]
    fn other_peoples_devices_keep_their_own_key() {
        let mut config = Config::default();
        config.set_group(Some(&Group::random()));
        let never = |_| false;
        config.remember_peer(1, "Phone", None, never);
        let link = Link { peer: 2, role: Role::Friend, group: Group::random() };
        config.add_link(&link, "Phone", never);
        // The same model of phone as yours: neither replaces the other
        config.remember_peer(2, "Phone", Some(Form::Phone), never);
        config.remember_peer(1, "Phone", Some(Form::Phone), never);
        assert_eq!(config.peers.len(), 2);
        let mut config: Config = serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();
        assert!(!config.drop_shared_group());
        assert_eq!(config.links(), [link]);
        // Joining another group of your own devices keeps it
        config.set_group(Some(&Group::random()));
        assert_eq!(config.links().len(), 1);
        config.add_own(2, "Phone", never);
        assert!(config.links().is_empty() && config.peers[0].role == Role::Own);
        config.unpair();
        assert!(!config.is_paired());
    }

    #[test]
    fn nicknames_last_until_unpaired() {
        let mut config = Config::default();
        config.remember_peer(1, "HONOR", None, |_| false);
        assert_eq!(config.display_name(1, "HONOR"), "HONOR");
        config.set_nickname(1, "  Anna's phone ");
        let mut config: Config = serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();
        // Paired again with another role
        config.add_link(&Link { peer: 1, role: Role::Child, group: Group::random() }, "HONOR", |_| false);
        assert_eq!(config.display_name(1, "HONOR"), "Anna's phone");
        config.set_nickname(1, " ");
        assert_eq!(config.display_name(1, "HONOR"), "HONOR");
        config.set_nickname(1, &"è".repeat(100));
        assert_eq!(config.display_name(1, "").chars().count(), MAX_NICKNAME);
        config.unpair();
        assert_eq!(config.display_name(1, "HONOR"), "HONOR");
    }

    #[test]
    fn the_list_goes_from_your_own_devices_to_friends() {
        let mut config = Config::default();
        for (id, role) in [(1, Role::Friend), (2, Role::Child), (3, Role::Partner), (4, Role::Parent)] {
            config.add_link(&Link { peer: id, role, group: Group::random() }, &format!("{id}"), |_| false);
        }
        config.remember_peer(5, "PC", None, |_| false);
        config.remember_peer(6, "Laptop", None, |_| false);
        assert_eq!(config.sorted_peers().iter().map(|p| p.id).collect::<Vec<_>>(), [5, 6, 3, 2, 4, 1]);
    }

    #[test]
    fn a_group_shared_with_someone_else_by_2_15_0_is_left() {
        let json = r#"{"device":1,"enabled":true,"group_id":5,"group_key":"00","peers":[{"id":2,"name":"Laptop"},{"id":3,"name":"Phone","role":"friend"}]}"#;
        let mut config: Config = serde_json::from_str(json).unwrap();
        assert!(config.drop_shared_group());
        assert!(!config.is_paired() && !config.enabled && config.pair_again);
        // With only your own devices nothing changes
        let mut config: Config = serde_json::from_str(&json.replace("friend", "own")).unwrap();
        assert!(!config.drop_shared_group());
        assert_eq!(config.peers.len(), 2);
    }
}
