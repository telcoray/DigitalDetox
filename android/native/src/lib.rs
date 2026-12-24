//! The Sync worker of the Windows app, built for Android.
//!
//! build.rs copies `src/sync/mod.rs` and `protocol.rs` from the Windows app, replacing only
//! the parts that depend on Windows (the saved configuration and the list of broadcast
//! addresses), so both apps speak exactly the same protocol.
//!
//! Java talks to it through a single native function, `NativeSync.call`, which takes a JSON
//! request (`{"op": "init", ...}`) and returns a JSON answer (`{"error": "..."}` on failure).
//! Device and group ids are 64-bit unsigned numbers, which Java's `long` can't hold, so they
//! travel as strings.

use std::net::Ipv4Addr;
use std::sync::{Mutex, mpsc};

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde_json::{Value, json};

// The worker logs with `log!`; Android has no log file yet, so the messages are dropped
macro_rules! log {
    ($($arg:tt)*) => {{
        let _ = format_args!($($arg)*);
    }};
}

// Some of it is only used on Windows (e.g. creating a group, which Java does here, or the
// Pomodoro plan, which Java reads from the JSON)
#[allow(dead_code, unused_imports)]
mod sync {
    include!(concat!(env!("OUT_DIR"), "/sync.rs"));
}

/// The running worker, and the events it has sent that Java hasn't collected yet
struct Engine {
    net: sync::Sync,
    events: mpsc::Receiver<sync::Event>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
/// Found by Java (Android has no GetAdaptersAddresses), read by the worker through `net`
static ADDRESSES: Mutex<Vec<Ipv4Addr>> = Mutex::new(Vec::new());

/// The broadcast addresses of the networks the phone is on
fn broadcasts() -> Vec<Ipv4Addr> {
    ADDRESSES.lock().map(|a| a.clone()).unwrap_or_default()
}

fn set_addresses(value: &Value) -> Result<(), String> {
    let addresses = value.as_array().ok_or("missing addresses")?;
    *ADDRESSES.lock().map_err(|_| "addresses unavailable")? =
        addresses.iter().filter_map(|a| a.as_str()?.parse().ok()).collect();
    Ok(())
}

/// A 64-bit id sent as a string
fn number(value: &Value) -> Result<u64, String> {
    value.as_str().ok_or("missing number")?.parse().map_err(|_| "bad number".into())
}

/// `{"id": "...", "key": [32 bytes]}`, or null for no group
fn group(value: &Value) -> Result<Option<sync::Group>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let key: Vec<u8> = serde_json::from_value(value["key"].clone()).map_err(|e| e.to_string())?;
    let key = key.try_into().map_err(|_| "bad key")?;
    Ok(Some(sync::Group { id: number(&value["id"])?, key }))
}

/// `[{"peer": "...", "role": "friend", "group": {"id": ..., "key": ...}}]`, other people's devices
fn links(value: &Value) -> Result<Vec<sync::Link>, String> {
    let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .map(|link| {
            Ok(sync::Link {
                peer: number(&link["peer"])?,
                role: serde_json::from_value(link["role"].clone()).map_err(|e| e.to_string())?,
                group: group(&link["group"])?.ok_or("missing key")?,
            })
        })
        .collect()
}

/// `[{"at": ms, "device": "..."}]`, the emergency exits as Java keeps them
fn exits_to_json(exits: &[sync::Exit]) -> Value {
    exits.iter().map(|e| json!({ "at": e.at, "device": e.device.to_string() })).collect()
}

fn exits_from_json(value: &Value) -> Vec<sync::Exit> {
    let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter_map(|e| Some(sync::Exit { at: e["at"].as_u64()?, device: number(&e["device"]).ok()? }))
        .collect()
}

fn event_to_json(event: sync::Event) -> Value {
    match event {
        sync::Event::Remote { role, device, name, form, version, shared, exits, in_use } => json!({
            "type": "remote",
            "role": role,
            "device": device.to_string(),
            "name": name,
            "form": form,
            "time": version.time,
            "author": version.device.to_string(),
            "shared": shared,
            "exits": exits_to_json(&exits),
            "in_use": in_use,
        }),
        sync::Event::Request { from, from_name, minutes, enforce } => json!({
            "type": "request",
            "from": from.to_string(),
            "from_name": from_name,
            "minutes": minutes,
            "enforce": enforce,
        }),
        sync::Event::Paired { device, name, group, role } => json!({
            "type": "paired",
            "device": device.to_string(),
            "name": name,
            "role": role,
            "group": group.map(|g| json!({ "id": g.id.to_string(), "key": g.key.to_vec() })),
        }),
        sync::Event::PairingFailed(reason) => json!({ "type": "error", "message": reason }),
    }
}

fn handle(request: Value) -> Result<Value, String> {
    let mut slot = ENGINE.lock().map_err(|_| "engine unavailable")?;
    match request["op"].as_str().unwrap_or("") {
        "init" => {
            // Already running: the service was started again
            if slot.is_some() {
                return Ok(json!({}));
            }
            set_addresses(&request["addresses"])?;
            let (sender, events) = mpsc::channel();
            let net = sync::Sync::start(
                number(&request["device"])?,
                request["name"].as_str().unwrap_or("Android").into(),
                // "phone" or "tablet", decided by Java from the screen size
                serde_json::from_value(request["form"].clone()).unwrap_or(sync::Form::Phone),
                group(&request["group"])?,
                links(&request["links"])?,
                request["enabled"].as_bool().unwrap_or(false),
                move |event| {
                    let _ = sender.send(event);
                },
            )
            .map_err(|e| e.to_string())?;
            net.publish(sync::Version::default(), sync::Shared::Idle);
            *slot = Some(Engine { net, events });
            return Ok(json!({}));
        }
        "close" => {
            *slot = None;
            return Ok(json!({}));
        }
        // Java keeps the emergency exits; the merging is the same as on Windows. Works without
        // the worker. Answers the merged list, and whether anything changed.
        "merge_exits" => {
            let mut known = exits_from_json(&request["known"]);
            let new = exits_from_json(&request["new"]);
            let now = request["now"].as_u64().ok_or("bad time")?;
            let changed = sync::merge_exits(&mut known, &new, now);
            return Ok(json!({ "exits": exits_to_json(&known), "changed": changed }));
        }
        _ => {}
    }

    let engine = slot.as_ref().ok_or("Sync is not running")?;
    match request["op"].as_str().unwrap_or("") {
        "publish" => {
            let version = sync::Version {
                time: request["time"].as_u64().ok_or("bad time")?,
                device: number(&request["device"])?,
            };
            let shared = serde_json::from_value(request["shared"].clone()).map_err(|e| e.to_string())?;
            engine.net.publish(version, shared);
        }
        // What the phone is doing, shared or not, for the people allowed to see it
        "status" => {
            engine.net.set_status(serde_json::from_value(request["shared"].clone()).map_err(|e| e.to_string())?);
        }
        "in_use" => engine.net.set_in_use(request["in_use"].as_bool().ok_or("missing in_use")?),
        "exits" => engine.net.add_exits(exits_from_json(&request["exits"])),
        "enable" => engine.net.set_enabled(request["enabled"].as_bool().unwrap_or(false)),
        "group" => engine.net.set_group(group(&request["group"])?),
        "links" => engine.net.set_links(links(&request["links"])?),
        "join" => {
            let code = request["code"].as_str().ok_or("missing code")?;
            if code.len() != 6 || !code.bytes().all(|c| c.is_ascii_digit()) {
                return Err("Enter six digits".into());
            }
            engine.net.join(code.into());
        }
        "request" => {
            let target = number(&request["target"])?;
            let minutes = request["minutes"].as_u64().ok_or("missing minutes")? as u32;
            let enforce = request["enforce"].as_bool().unwrap_or(false);
            engine.net.send_request(target, minutes, enforce);
        }
        "invite" => {
            let code = sync::random_code();
            let role: sync::Role = serde_json::from_value(request["role"].clone()).unwrap_or(sync::Role::Own);
            engine.net.invite(code.clone(), role);
            return Ok(json!({ "code": code }));
        }
        "cancel" => engine.net.cancel_pairing(),
        "addresses" => {
            set_addresses(&request["addresses"])?;
            engine.net.refresh_network();
        }
        "poll" => {
            let events: Vec<Value> = engine.events.try_iter().map(event_to_json).collect();
            // How far the paired devices' agreed time is from this phone's clock (clock.rs)
            return Ok(json!({ "events": events, "clock_offset": sync::clock_offset_ms() }));
        }
        _ => return Err("unknown operation".into()),
    }
    Ok(json!({}))
}

/// `NativeSync.call(String)`. A panic must not cross into Java, so it becomes an error answer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_telcoray_digitaldetox_NativeSync_call(
    mut env: JNIEnv,
    _class: JClass,
    input: JString,
) -> jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let input: String = env.get_string(&input).map_err(|e| e.to_string())?.into();
        handle(serde_json::from_str(&input).map_err(|e| e.to_string())?)
    }))
    .unwrap_or_else(|_| Err("Native Sync failure".into()))
    .unwrap_or_else(|e| json!({ "error": e }));
    env.new_string(result.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
