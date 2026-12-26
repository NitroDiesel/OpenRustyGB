//! Controller inventory, color authority and request handling. No socket I/O.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use openrustygb_domain::{ControllerDescription, Rgb8};
use openrustygb_driver_api::HidEndpointInfo;
use openrustygb_driver_hyperx_pulsefire_haste2::description as haste2_description;
use openrustygb_protocol::{
    CLIENT_NAME_PACKET, CONTROLLER_DATA_PACKET, PROTOCOL_VERSION, SdkPacket,
};

use super::wire::{self, Status};
use super::{log, unique_haste2};

/// How long after startup the single physical preview can still be accepted.
pub(super) const PREVIEW_WINDOW: Duration = Duration::from_secs(30);

const MAX_LOGGED_NAME: usize = 64;

/// What color requests may do. It is fixed when the server starts.
pub(super) enum Access {
    ReadOnly,
    /// Colors change in memory only.
    Virtual(Profiles),
    /// Runs the bounded preview on the endpoint found at startup.
    PreviewOnce(Preview),
}

pub(super) type Preview = Box<dyn Fn(Rgb8, &HidEndpointInfo) -> Result<(), String> + Send + Sync>;

/// Read-only access to saved color profiles.
#[derive(Clone, Copy, Debug)]
pub(super) struct Profiles {
    pub(super) list: fn() -> Result<Vec<String>, String>,
    pub(super) load: fn(&str) -> Result<[u8; 3], String>,
}

impl fmt::Debug for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ReadOnly => "ReadOnly",
            Self::Virtual(_) => "Virtual",
            Self::PreviewOnce(_) => "PreviewOnce",
        })
    }
}

/// The server lists one controller at most, because an ambiguous match is refused.
#[derive(Debug)]
struct Listed {
    /// Stable while the same endpoint stays listed. Never reused.
    id: u32,
    /// `None` for the virtual wheel.
    endpoint: Option<HidEndpointInfo>,
    description: ControllerDescription,
}

#[derive(Debug)]
struct State {
    listed: Option<Listed>,
    next_id: u32,
    /// `RGBColor` of the only LED. Only the virtual wheel changes it, because the
    /// physical color cannot be read. Zero is what upstream sends before a write.
    color: u32,
    /// Deadline of the unused preview permission. After startup it is only cleared.
    preview_until: Option<Instant>,
    active_profile: String,
}

impl State {
    /// `NetworkServer::index_from_id`: v6 uses IDs, older versions use indices.
    fn find(&self, version: u32, id: u32) -> Option<&Listed> {
        self.listed
            .as_ref()
            .filter(|listed| id == if version >= 6 { listed.id } else { 0 })
    }

    /// Lists `endpoint` under an ID that no earlier controller had.
    fn list(&mut self, endpoint: Option<HidEndpointInfo>) {
        self.listed = endpoint.map(|endpoint| {
            let id = self.next_id;
            self.next_id += 1;
            Listed {
                id,
                endpoint: Some(endpoint),
                description: haste2_description(),
            }
        });
    }
}

// Pending notifications are bits. Repeats coalesce, so a slow client cannot
// build a backlog, and payloads are built from the current state on delivery.
const LIST: u8 = 1;
const LEDS: u8 = 1 << 1;
const PROFILE: u8 = 1 << 2;
const CLOSED: u8 = 1 << 7;

/// What one connection negotiated and what it still has to be told.
#[derive(Debug, Default)]
pub(super) struct Client {
    /// Stays 0 until the client negotiates.
    protocol: AtomicU32,
    flags: AtomicU32,
    named: AtomicBool,
    pending: Mutex<u8>,
    wake: Condvar,
}

impl Client {
    fn notify(&self, bits: u8) {
        *lock(&self.pending) |= bits;
        self.wake.notify_one();
    }

    pub(super) fn close(&self) {
        self.notify(CLOSED);
    }

    /// Waits for a notification. Returns `false` once the connection is closed.
    pub(super) fn wait(&self) -> bool {
        let mut pending = lock(&self.pending);
        while *pending == 0 {
            pending = self
                .wake
                .wait(pending)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *pending & CLOSED == 0
    }
}

#[derive(Debug)]
pub(super) struct Server {
    access: Access,
    state: Mutex<State>,
    clients: Mutex<Vec<Weak<Client>>>,
    joined: Condvar,
    /// Keeps enumeration and the preview from using the HID library at once.
    hid: Mutex<()>,
}

/// Every critical section leaves its data valid, so a poisoned lock is usable.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    /// `endpoint` must come from a unique exact match. In preview mode the
    /// window starts now and only covers this endpoint.
    pub(super) fn new(access: Access, endpoint: Option<HidEndpointInfo>) -> Self {
        let mut state = State {
            listed: None,
            next_id: 0,
            color: 0,
            preview_until: None,
            active_profile: String::new(),
        };
        if matches!(access, Access::Virtual(_)) {
            state.listed = Some(Listed {
                id: 0,
                endpoint: None,
                description: virtual_description(),
            });
        } else {
            state.list(endpoint);
        }
        if matches!(access, Access::PreviewOnce(_)) && state.listed.is_some() {
            state.preview_until = Some(Instant::now() + PREVIEW_WINDOW);
        }
        Self {
            access,
            state: Mutex::new(state),
            clients: Mutex::default(),
            joined: Condvar::new(),
            hid: Mutex::default(),
        }
    }

    pub(super) fn join(&self) -> Arc<Client> {
        let client = Arc::new(Client::default());
        let mut clients = lock(&self.clients);
        clients.retain(|client| client.strong_count() > 0);
        clients.push(Arc::downgrade(&client));
        self.joined.notify_all();
        client
    }

    /// Blocks while nothing depends on a current inventory: no client is
    /// connected and no preview permission is left to revoke.
    pub(super) fn wait_until_watched(&self) {
        let mut clients = lock(&self.clients);
        loop {
            clients.retain(|client| client.strong_count() > 0);
            if !clients.is_empty() || self.preview_allowed() {
                return;
            }
            clients = self
                .joined
                .wait(clients)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub(super) fn preview_allowed(&self) -> bool {
        lock(&self.state)
            .preview_until
            .is_some_and(|until| Instant::now() < until)
    }

    /// Marks a notification for every client. This never waits for a socket.
    fn signal(&self, bits: u8) {
        lock(&self.clients).retain(|client| {
            let client = client.upgrade();
            if let Some(client) = &client {
                client.notify(bits);
            }
            client.is_some()
        });
    }

    /// Enumerates once and applies the result. A failed enumeration withdraws the
    /// wheel, because nothing shows that it is still there.
    pub(super) fn scan<E>(
        &self,
        enumerate: impl FnOnce() -> Result<Vec<HidEndpointInfo>, E>,
    ) -> Result<(), E> {
        let _hid = lock(&self.hid);
        let inventory = enumerate();
        let endpoint = inventory
            .as_ref()
            .ok()
            .and_then(|all| unique_haste2(all, None).ok());
        self.observe(endpoint);
        inventory.map(|_| ())
    }

    fn observe(&self, endpoint: Option<&HidEndpointInfo>) {
        let mut state = lock(&self.state);
        let current = state
            .listed
            .as_ref()
            .and_then(|listed| listed.endpoint.as_ref());
        if current == endpoint {
            return;
        }
        // The endpoint found at startup is gone. If it returns, the permission
        // does not.
        let revoked = state.preview_until.take().is_some();
        state.list(endpoint.cloned());
        drop(state);
        log(if endpoint.is_some() {
            "SDK inventory: a Haste 2 was connected."
        } else {
            "SDK inventory: no unique Haste 2 is available."
        });
        if revoked {
            log("The physical preview permission ended because the wheel changed.");
        }
        self.signal(LIST);
    }

    /// Takes the notifications that `client` is still owed.
    pub(super) fn notifications(&self, client: &Client) -> Vec<SdkPacket> {
        let bits = {
            let mut pending = lock(&client.pending);
            let bits = *pending;
            *pending &= CLOSED;
            bits
        };
        let version = client.protocol.load(Relaxed);
        let mut packets = Vec::new();
        if bits & LIST != 0 {
            packets.push(wire::packet(0, wire::DEVICE_LIST_UPDATED, Vec::new()));
        }
        // Upstream only sends these to v6 clients that announce support.
        let supports = |flag| version >= 6 && client.flags.load(Relaxed) & flag != 0;
        let state = lock(&self.state);
        if bits & LEDS != 0
            && supports(wire::SUPPORTS_CONTROLLERS)
            && let Some(listed) = &state.listed
        {
            packets.push(wire::color_signal(listed.id, state.color));
        }
        if bits & PROFILE != 0 && supports(wire::SUPPORTS_PROFILES) {
            let name = wire::c_string(&state.active_profile);
            packets.push(wire::packet(0, wire::ACTIVE_PROFILE_CHANGED, name));
        }
        packets
    }

    fn describe(&self, listed: &Listed, color: u32, version: u32) -> Vec<u8> {
        let flags = match self.access {
            Access::Virtual(_) => wire::FLAG_LOCAL | wire::FLAG_VIRTUAL,
            _ => wire::FLAG_LOCAL,
        };
        wire::controller_data(&listed.description, color, flags, version)
    }

    /// Handles one request. An accepted physical preview returns after it ends,
    /// so its acknowledgement reports the result.
    pub(super) fn respond(&self, client: &Client, request: &SdkPacket) -> Vec<SdkPacket> {
        let mut replies = Vec::new();
        let status = match request.packet_id {
            wire::CONTROLLER_COUNT | CONTROLLER_DATA_PACKET => {
                self.discover(client, request, &mut replies)
            }
            wire::PROTOCOL | CLIENT_NAME_PACKET | wire::CLIENT_FLAGS | wire::CLIENT_HOSTNAME => {
                self.negotiate(client, request, &mut replies)
            }
            wire::PROFILE_LIST..=wire::CLEAR_ACTIVE_PROFILE => self.profile(request, &mut replies),
            // Some clients ask for this list on connect and block without a reply.
            wire::PLUGIN_LIST => {
                replies.push(wire::packet(0, request.packet_id, wire::name_list(&[])));
                Status::Ok
            }
            wire::UPDATE_LEDS | wire::UPDATE_ZONE_LEDS | wire::UPDATE_SINGLE_LED => {
                self.set_color(client, request)
            }
            wire::SET_CUSTOM_MODE | wire::UPDATE_MODE => self.set_mode(client, request),
            // The other `RGBController` requests that change a zone, mode or
            // setting, including the one that saves to the device.
            1000..=1005 | 1102 | 1103 | 1130 | 1131 => Status::NotAllowed,
            _ => Status::Unsupported,
        };
        if client.protocol.load(Relaxed) >= 6 {
            replies.push(wire::ack(request.device_id, request.packet_id, status));
        }
        replies
    }

    fn discover(
        &self,
        client: &Client,
        request: &SdkPacket,
        replies: &mut Vec<SdkPacket>,
    ) -> Status {
        let negotiated = client.protocol.load(Relaxed);
        let state = lock(&self.state);
        if request.packet_id == wire::CONTROLLER_COUNT {
            let mut payload = u32::from(state.listed.is_some()).to_le_bytes().to_vec();
            if negotiated >= 6
                && let Some(listed) = &state.listed
            {
                payload.extend(listed.id.to_le_bytes());
            }
            replies.push(wire::packet(0, wire::CONTROLLER_COUNT, payload));
            return Status::Ok;
        }
        // Before v6 the request names the layout. Later it is negotiated.
        let version = if negotiated >= 6 {
            negotiated
        } else {
            wire::payload_u32(request)
                .unwrap_or(0)
                .min(PROTOCOL_VERSION)
        };
        let Some(listed) = state.find(version, request.device_id) else {
            return Status::InvalidId;
        };
        let data = wire::sized_block(&self.describe(listed, state.color, version));
        replies.push(wire::packet(
            request.device_id,
            CONTROLLER_DATA_PACKET,
            data,
        ));
        Status::Ok
    }

    fn negotiate(
        &self,
        client: &Client,
        request: &SdkPacket,
        replies: &mut Vec<SdkPacket>,
    ) -> Status {
        let negotiated = client.protocol.load(Relaxed);
        let mut reply = |id, payload| replies.push(wire::packet(0, id, payload));
        match request.packet_id {
            wire::PROTOCOL => {
                // An empty request keeps the version, another wrong size resets it.
                let version = if request.payload.is_empty() {
                    negotiated
                } else {
                    wire::payload_u32(request)
                        .unwrap_or(0)
                        .min(PROTOCOL_VERSION)
                };
                client.protocol.store(version, Relaxed);
                reply(wire::PROTOCOL, PROTOCOL_VERSION.to_le_bytes().to_vec());
                if version >= 6 {
                    let kind = match self.access {
                        Access::ReadOnly => "read-only",
                        Access::Virtual(_) => "virtual wheel",
                        Access::PreviewOnce(_) => "one preview",
                    };
                    let name = format!("OpenRustyGB {} ({kind})", env!("CARGO_PKG_VERSION"));
                    reply(wire::SERVER_NAME, wire::c_string(&name));
                }
                non_empty(request)
            }
            wire::CLIENT_FLAGS => {
                let asked = wire::payload_u32(request);
                if let Some(flags) = asked {
                    client.flags.store(flags, Relaxed);
                }
                if negotiated >= 6 {
                    // Local-client authority is never granted, even on request.
                    let flags = match self.access {
                        Access::Virtual(_) => wire::SUPPORTS_CONTROLLERS | wire::SUPPORTS_PROFILES,
                        _ => wire::SUPPORTS_CONTROLLERS,
                    };
                    reply(wire::SERVER_FLAGS, flags.to_le_bytes().to_vec());
                }
                asked.map_or(Status::InvalidData, |_| Status::Ok)
            }
            wire::CLIENT_HOSTNAME => {
                if negotiated >= 6 {
                    reply(wire::SERVER_HOSTNAME, wire::c_string("localhost"));
                }
                non_empty(request)
            }
            _ => {
                let status = non_empty(request);
                // Log once per connection, escaped, so a client cannot flood or
                // forge lines.
                if status == Status::Ok && !client.named.swap(true, Relaxed) {
                    let name = logged_name(&request.payload);
                    log(&format!("SDK client connected: {name:?}"));
                }
                status
            }
        }
    }

    /// Profiles are read from disk in virtual mode only and are never written.
    fn profile(&self, request: &SdkPacket, replies: &mut Vec<SdkPacket>) -> Status {
        let mut reply = |payload| replies.push(wire::packet(0, request.packet_id, payload));
        let Access::Virtual(profiles) = &self.access else {
            return if request.packet_id == wire::PROFILE_LIST {
                reply(wire::name_list(&[]));
                Status::Ok
            } else {
                Status::Unsupported
            };
        };
        match request.packet_id {
            wire::PROFILE_LIST => {
                let names = (profiles.list)();
                // Older clients block without a list. Only v6 can see the error.
                reply(wire::name_list(names.as_deref().unwrap_or_default()));
                names.map_or(Status::Generic, |_| Status::Ok)
            }
            wire::LOAD_PROFILE => {
                let Ok(name) = str::from_utf8(wire::trim_nuls(&request.payload)) else {
                    return Status::InvalidData;
                };
                let Ok([r, g, b]) = (profiles.load)(name) else {
                    return Status::InvalidData;
                };
                let mut state = lock(&self.state);
                state.color = u32::from_le_bytes([r, g, b, 0]);
                name.clone_into(&mut state.active_profile);
                drop(state);
                self.signal(LEDS | PROFILE);
                Status::Ok
            }
            wire::ACTIVE_PROFILE => {
                reply(wire::c_string(&lock(&self.state).active_profile));
                Status::Ok
            }
            wire::CLEAR_ACTIVE_PROFILE => {
                lock(&self.state).active_profile.clear();
                self.signal(PROFILE);
                Status::Ok
            }
            // Upstream needs local-client authority for these.
            wire::SAVE_PROFILE | wire::DELETE_PROFILE | wire::UPLOAD_PROFILE => {
                match non_empty(request) {
                    Status::Ok => Status::NotAllowed,
                    status => status,
                }
            }
            _ => Status::Unsupported,
        }
    }

    /// `SetCustomMode` and `UpdateMode` on a controller without modes.
    fn set_mode(&self, client: &Client, request: &SdkPacket) -> Status {
        if !matches!(self.access, Access::Virtual(_)) {
            return Status::NotAllowed;
        }
        let update = request.packet_id == wire::UPDATE_MODE;
        if update && request.payload.is_empty() {
            return Status::InvalidData;
        }
        let version = client.protocol.load(Relaxed);
        if lock(&self.state).find(version, request.device_id).is_none() {
            return Status::InvalidId;
        }
        if update {
            return Status::InvalidData; // Every mode index is out of range.
        }
        Status::Ok // There is no custom mode to select.
    }

    fn set_color(&self, client: &Client, request: &SdkPacket) -> Status {
        if matches!(self.access, Access::ReadOnly) {
            return Status::NotAllowed;
        }
        // Upstream checks these before the controller ID.
        if request.payload.is_empty()
            || (request.packet_id == wire::UPDATE_SINGLE_LED && request.payload.len() != 8)
        {
            return Status::InvalidData;
        }
        let version = client.protocol.load(Relaxed);
        let mut state = lock(&self.state);
        let Some(listed) = state.find(version, request.device_id) else {
            return Status::InvalidId;
        };
        let endpoint = listed.endpoint.clone();
        let color = match wire::color_update(request) {
            Ok(color) => color,
            Err(status) => return status,
        };
        let Access::PreviewOnce(preview) = &self.access else {
            if let Some(color) = color {
                state.color = color;
            }
            drop(state);
            self.signal(LEDS);
            return Status::Ok;
        };

        // Upstream would resend the current color, which is unknown here.
        let Some(color) = color else {
            return Status::InvalidData;
        };
        // The permission ends here, whether or not the preview succeeds.
        let in_time = state
            .preview_until
            .take()
            .is_some_and(|until| Instant::now() < until);
        drop(state);
        let (true, Some(endpoint)) = (in_time, endpoint) else {
            return Status::NotAllowed;
        };
        log("An SDK client started the only physical preview (3 seconds).");
        let [r, g, b, _] = color.to_le_bytes();
        let result = {
            let _hid = lock(&self.hid);
            preview(Rgb8::new(r, g, b), &endpoint)
        };
        match result {
            Ok(()) => {
                log("The physical preview ended. The visible color was not checked.");
                Status::Ok
            }
            Err(error) => {
                log(&format!("The physical preview failed: {error}"));
                Status::Generic
            }
        }
    }

    #[cfg(test)]
    pub(super) fn expire_preview(&self) {
        let mut state = lock(&self.state);
        state.preview_until = state.preview_until.map(|_| Instant::now());
    }
}

/// The same shape as the Haste 2, under a name that cannot pass for hardware.
fn virtual_description() -> ControllerDescription {
    ControllerDescription {
        name: "OpenRustyGB Virtual Wheel".into(),
        vendor: "OpenRustyGB".into(),
        description: "Software only. No hardware is controlled.".into(),
        ..haste2_description()
    }
}

fn non_empty(request: &SdkPacket) -> Status {
    if request.payload.is_empty() {
        Status::InvalidData
    } else {
        Status::Ok
    }
}

pub(super) fn logged_name(payload: &[u8]) -> String {
    let end = payload
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(payload.len());
    String::from_utf8_lossy(&payload[..end])
        .chars()
        .take(MAX_LOGGED_NAME)
        .collect()
}
