//! Philips Hue (native `PhilipsHueController`).
//!
//! Detection reads saved bridge 0 and does not call `findBridges`. A color
//! light is one Hue `PUT` after the vendored CIE conversion. Entertainment is
//! a `HueStream` datagram on UDP port 2100. This crate does not open the network.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Settings object name.
pub const SETTINGS_KEY: &str = "PhilipsHueDevices";
/// Entertainment UDP port.
pub const ENTERTAINMENT_PORT: u16 = 2100;
/// `HueStream` header size.
pub const ENTERTAINMENT_HEADER_SIZE: usize = 16;
/// Bytes per entertainment light.
pub const ENTERTAINMENT_LIGHT_SIZE: usize = 9;
/// Keepalive sleep. This crate does not wait.
pub const KEEPALIVE_SLEEP_MS: u64 = 1_000;
/// A connected stream resends only after this many milliseconds. Equality does not resend.
pub const KEEPALIVE_RESEND_AFTER_MS: u64 = 5_000;
/// `OpenRGB` passes transition 0. The library default of 4 is omitted from the body.
pub const LIGHT_TRANSITION: u8 = 0;
/// Library default transition. It is not the value `OpenRGB` sends.
pub const LIBRARY_DEFAULT_TRANSITION: u8 = 4;
/// TLS identity hostname used after a successful stream start.
pub const STREAM_HOSTNAME: &str = "localhost";

/// Plain light description.
pub const DESCRIPTION: &str = "Philips Hue Device";
/// Entertainment description. Mode changes compare this string.
pub const ENTERTAINMENT_DESCRIPTION: &str = "Philips Hue Entertainment Mode Device";
/// Zone and LED name.
pub const ZONE_NAME: &str = "RGB Light";
/// LED name. Every entertainment LED uses this same name.
pub const LED_NAME: &str = "RGB Light";
/// Group type that becomes an entertainment device.
pub const ENTERTAINMENT_GROUP: &str = "Entertainment";

/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// Direct mode value.
pub const MODE_DIRECT: u8 = 0;
/// Entertainment starts here. Direct is not selected during detection.
pub const MODE_DISCONNECTED: u8 = 1;

/// CIE `xy` pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xy {
    /// `x` coordinate.
    pub x: f32,
    /// `y` coordinate.
    pub y: f32,
}

/// Triangle used by `RGB::toXY(gamut)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gamut {
    /// Red corner.
    pub red: Xy,
    /// Green corner.
    pub green: Xy,
    /// Blue corner.
    pub blue: Xy,
}

/// Gamut A.
pub const GAMUT_A: Gamut = Gamut {
    red: Xy { x: 0.704, y: 0.296 },
    green: Xy {
        x: 0.2151,
        y: 0.7106,
    },
    blue: Xy { x: 0.138, y: 0.08 },
};
/// Gamut B.
pub const GAMUT_B: Gamut = Gamut {
    red: Xy { x: 0.675, y: 0.322 },
    green: Xy { x: 0.409, y: 0.518 },
    blue: Xy { x: 0.167, y: 0.04 },
};
/// Gamut C.
pub const GAMUT_C: Gamut = Gamut {
    red: Xy { x: 0.692, y: 0.308 },
    green: Xy { x: 0.17, y: 0.7 },
    blue: Xy { x: 0.153, y: 0.048 },
};
/// Maximum gamut used when the light gamut is unknown.
pub const GAMUT_MAX: Gamut = Gamut {
    red: Xy { x: 1.0, y: 0.0 },
    green: Xy { x: 0.0, y: 1.0 },
    blue: Xy { x: 0.0, y: 0.0 },
};

/// `xy` plus the brightness fraction from `toXY`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XyColor {
    /// CIE coordinate.
    pub xy: Xy,
    /// Brightest channel, from 0 to 1. Black is 0.
    pub brightness: f32,
}

/// One saved bridge. `None` means the JSON key is absent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedBridge {
    /// `ip`.
    pub ip: Option<String>,
    /// `mac`.
    pub mac: Option<String>,
    /// `username`.
    pub username: Option<String>,
    /// `clientkey`.
    pub client_key: Option<String>,
    /// `autoconnect`.
    pub autoconnect: Option<bool>,
    /// `entertainment`.
    pub entertainment: Option<bool>,
}

/// A bridge that `getBridge` returned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveSession {
    /// Username reported by the bridge.
    pub username: String,
    /// Client key reported by the bridge.
    pub client_key: String,
}

/// One group from `groups().getAll()`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupInfo {
    /// Group id.
    pub id: i32,
    /// Group name.
    pub name: String,
    /// Group type. Only `Entertainment` is registered.
    pub group_type: String,
    /// Light ids, in bridge order.
    pub light_ids: Vec<i32>,
}

/// One light from `lights().getAll()`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LightInfo {
    /// Light id.
    pub id: i32,
    /// `getModelId`.
    pub model_id: String,
    /// `getSwVersion`.
    pub version: String,
    /// `getManufacturername`.
    pub manufacturer: String,
    /// `getUId`.
    pub unique_id: String,
    /// `hasColorControl`.
    pub has_color: bool,
}

/// Inputs to detection. `session` is `None` when the bridge call throws.
#[derive(Clone, Copy, Debug)]
pub struct DetectInput<'a> {
    /// Saved bridges. Only index 0 can be used.
    pub bridges: &'a [SavedBridge],
    /// Connected session. `None` is the caught exception path.
    pub session: Option<&'a LiveSession>,
    /// Groups. Used only when the re-read entertainment flag is set.
    pub groups: &'a [GroupInfo],
    /// Lights. Used only when that flag is clear.
    pub lights: &'a [LightInfo],
}

/// One registered controller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Registered {
    /// Entertainment group. The name keeps the empty manufacturer prefix.
    Entertainment {
        /// `" " + group name`.
        name: String,
        /// `IP: {bridge ip}`.
        location: String,
        /// Light ids.
        light_ids: Vec<i32>,
        /// Detection leaves this at disconnected.
        active_mode: u8,
    },
    /// Color light.
    Light {
        /// `manufacturer + " " + model`.
        name: String,
        /// `IP: {bridge ip}`.
        location: String,
        /// Software version.
        version: String,
        /// Unique id.
        serial: String,
        /// Light id.
        id: i32,
    },
}

/// Detection result. Bridge discovery is not represented because it is not called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detection {
    /// True when saved bridge 0 exists.
    pub considered_bridge: bool,
    /// Saved IP, or empty.
    pub ip: String,
    /// Saved MAC, or empty.
    pub mac: String,
    /// Replacement for bridge 0 when the username or client key must be stored.
    pub saved: Option<SavedBridge>,
    /// Entertainment flag after the optional save.
    pub use_entertainment: bool,
    /// Autoconnect flag after the optional save. The connect block is commented out.
    pub autoconnect: bool,
    /// Registered devices.
    pub devices: Vec<Registered>,
}

/// Current light state used by `commit` and `trimRequest`.
#[derive(Clone, Debug, PartialEq)]
pub struct LightState {
    /// Missing `on` uses the library's two different defaults.
    pub on: Option<bool>,
    /// Missing `colormode` does not match `xy`.
    pub colormode: Option<String>,
    /// Stored `xy`, when present.
    pub xy: Option<(f32, f32)>,
    /// Stored `bri`, when present.
    pub bri: Option<i32>,
}

/// One light `PUT` body after trim.
#[derive(Clone, Debug, PartialEq)]
pub struct LightPut {
    /// `/api/{username}/lights/{id}/state`.
    pub uri: String,
    /// CIE pair, when it survived trim.
    pub xy: Option<(f32, f32)>,
    /// Brightness 0 through 254.
    pub bri: Option<i32>,
    /// Power bit added by `commit`.
    pub on: Option<bool>,
    /// Present because `OpenRGB`'s transition is not 4.
    pub transitiontime: Option<u16>,
}

/// Result of one `SetColor` call.
#[derive(Clone, Debug, PartialEq)]
pub struct LightSend {
    /// True when `setColorRGB` is invoked. A repeated black does not call it.
    pub called: bool,
    /// `PUT` body. Absent when the call is skipped, the light has no color strategy, or trim leaves only a transition.
    pub put: Option<LightPut>,
    /// Dark flag after the call. It updates even when the transfer fails.
    pub dark: bool,
}

/// Stream start or stop body.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StreamRequest {
    /// `/api/{username}/groups/{id}`.
    pub uri: String,
    /// `stream.active`.
    pub active: bool,
}

/// What an entertainment mode change does to other controllers and to this stream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeChange {
    /// Other entertainment controllers currently in Direct. They are forced to Disconnected.
    pub disconnect_indexes: Vec<usize>,
    /// This controller calls `Connect`.
    pub connect: bool,
    /// This controller calls `Disconnect`.
    pub disconnect_self: bool,
}

/// One controller visible to `DeviceUpdateMode`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControllerView<'a> {
    /// Description string.
    pub description: &'a str,
    /// Active mode.
    pub mode: u8,
}

/// Arguments for one light color.
#[derive(Clone, Copy, Debug)]
pub struct LightInput<'a> {
    /// Dark flag before this color.
    pub dark: bool,
    /// Requested color.
    pub color: Rgb8,
    /// False when `colorHueStrategy` is null. The call returns false and sends nothing.
    pub has_strategy: bool,
    /// Bridge username.
    pub username: &'a str,
    /// Light id.
    pub light_id: i32,
    /// Light gamut.
    pub gamut: Gamut,
    /// State used by `commit` and trim.
    pub state: &'a LightState,
}

/// Rejected before a network body is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Entertainment color count is not the light count.
    Count,
    /// `startStreaming` throws when the client key is empty.
    ClientKey,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Count => "Philips Hue Entertainment color count does not match the group",
            Self::ClientKey => "Philips Hue Entertainment cannot stream without a client key",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Hue HTTP. A failed `PUT` does not stop the next one.
pub trait HueHttp {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `PUT` one JSON body.
    ///
    /// # Errors
    /// Returns the transport error. Later requests are still attempted.
    fn put_stream(&mut self, request: &StreamRequest) -> Result<(), Self::Error>;

    /// `PUT` one light state.
    ///
    /// # Errors
    /// Returns the transport error.
    fn put_light(&mut self, put: &LightPut) -> Result<(), Self::Error>;
}

/// Entertainment datagram write. A negative result stops the loop.
pub trait HueDatagram {
    /// Transport error, including a negative `mbedtls_ssl_write` result.
    type Error: Send + Sync + 'static;

    /// Write the datagram.
    ///
    /// # Errors
    /// Returns the transport error. No further write is attempted.
    fn write_datagram(&mut self, bytes: &[u8]) -> Result<usize, Self::Error>;
}

const fn xy(x: f32, y: f32) -> Xy {
    Xy { x, y }
}

fn sign(point: Xy, first: Xy, second: Xy) -> f32 {
    (point.x - second.x) * (first.y - second.y) - (first.x - second.x) * (point.y - second.y)
}

fn right_of(point: Xy, first: Xy, second: Xy) -> bool {
    sign(point, first, second) < 0.0
}

fn project(point: Xy, first: Xy, second: Xy) -> Xy {
    let ab_x = second.x - first.x;
    let ab_y = second.y - first.y;
    let length_sq = ab_x * ab_x + ab_y * ab_y;
    let dot = (point.x - first.x) * ab_x + (point.y - first.y) * ab_y;
    xy(
        first.x + ab_x * dot / length_sq,
        first.y + ab_y * dot / length_sq,
    )
}

/// Hue JSON float compare. The tolerance is `1e-4`.
#[must_use]
pub fn float_equals(left: f32, right: f32) -> bool {
    (left - right).abs() <= 1e-4
}

/// `ColorGamut::contains`.
#[must_use]
pub fn gamut_contains(gamut: Gamut, point: Xy) -> bool {
    !right_of(point, gamut.red, gamut.green)
        && !right_of(point, gamut.green, gamut.blue)
        && !right_of(point, gamut.blue, gamut.red)
}

/// `ColorGamut::corrected`.
#[must_use]
pub fn gamut_corrected(gamut: Gamut, point: Xy) -> Xy {
    if right_of(point, gamut.red, gamut.green) {
        if right_of(point, gamut.green, gamut.blue) {
            gamut.green
        } else if right_of(point, gamut.blue, gamut.red) {
            gamut.red
        } else {
            project(point, gamut.red, gamut.green)
        }
    } else if right_of(point, gamut.green, gamut.blue) {
        if right_of(point, gamut.blue, gamut.red) {
            gamut.blue
        } else {
            project(point, gamut.green, gamut.blue)
        }
    } else if right_of(point, gamut.blue, gamut.red) {
        project(point, gamut.blue, gamut.red)
    } else {
        point
    }
}

fn channel(value: u8) -> f32 {
    let linear = f32::from(value) / 255.0;
    if linear > 0.040_45 {
        ((linear + 0.055) / 1.055).powf(2.4)
    } else {
        linear / 12.92
    }
}

/// `RGB::toXY` without a gamut. Black is white at brightness 0.
#[must_use]
pub fn to_xy(color: Rgb8) -> XyColor {
    if color.r == 0 && color.g == 0 && color.b == 0 {
        return XyColor {
            xy: xy(0.322_726_73, 0.329_022_9),
            brightness: 0.0,
        };
    }
    let red = channel(color.r);
    let green = channel(color.g);
    let blue = channel(color.b);
    let x = red * 0.664_511 + green * 0.154_324 + blue * 0.162_028;
    let y = red * 0.283_881 + green * 0.668_433 + blue * 0.047_685;
    let z = red * 0.000_088 + green * 0.072_310 + blue * 0.986_039;
    let sum = x + y + z;
    XyColor {
        xy: xy(x / sum, y / sum),
        brightness: f32::from(color.r.max(color.g).max(color.b)) / 255.0,
    }
}

/// `RGB::toXY(gamut)`.
#[must_use]
pub fn to_xy_gamut(color: Rgb8, gamut: Gamut) -> XyColor {
    let mut color = to_xy(color);
    if !gamut_contains(gamut, color.xy) {
        color.xy = gamut_corrected(gamut, color.xy);
    }
    color
}

fn round_bri(brightness: f32) -> i32 {
    let rounded = (brightness * 254.0).round();
    if rounded <= 0.0 {
        0
    } else if rounded >= 254.0 {
        254
    } else {
        let mut bri = 0i32;
        let mut cursor = 0.0f32;
        while cursor + 0.5 < rounded && bri < 254 {
            bri += 1;
            cursor += 1.0;
        }
        bri
    }
}

fn clamp_unit(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// Bridge count. A missing `bridges` array is 0. Extra bridges are still counted.
#[must_use]
pub fn bridge_count(bridges: &[SavedBridge]) -> usize {
    bridges.len()
}

fn field_string(value: Option<&String>) -> String {
    value.cloned().unwrap_or_default()
}

/// Saved IP. A missing key is empty. This does not insert a null bridge.
#[must_use]
pub fn bridge_ip(bridges: &[SavedBridge], index: usize) -> String {
    bridges
        .get(index)
        .map(|bridge| field_string(bridge.ip.as_ref()))
        .unwrap_or_default()
}

/// Saved MAC.
#[must_use]
pub fn bridge_mac(bridges: &[SavedBridge], index: usize) -> String {
    bridges
        .get(index)
        .map(|bridge| field_string(bridge.mac.as_ref()))
        .unwrap_or_default()
}

/// Saved username. A missing key is empty.
#[must_use]
pub fn bridge_username(bridges: &[SavedBridge], index: usize) -> String {
    bridges
        .get(index)
        .map(|bridge| field_string(bridge.username.as_ref()))
        .unwrap_or_default()
}

/// Saved client key.
#[must_use]
pub fn bridge_client_key(bridges: &[SavedBridge], index: usize) -> String {
    bridges
        .get(index)
        .map(|bridge| field_string(bridge.client_key.as_ref()))
        .unwrap_or_default()
}

/// Saved autoconnect. A missing key is false.
#[must_use]
pub fn bridge_autoconnect(bridges: &[SavedBridge], index: usize) -> bool {
    bridges
        .get(index)
        .and_then(|bridge| bridge.autoconnect)
        .unwrap_or(false)
}

/// Saved entertainment flag. A missing key is false.
#[must_use]
pub fn bridge_entertainment(bridges: &[SavedBridge], index: usize) -> bool {
    bridges
        .get(index)
        .and_then(|bridge| bridge.entertainment)
        .unwrap_or(false)
}

/// True when the username key exists, including an empty string.
#[must_use]
pub fn bridge_has_username(bridges: &[SavedBridge], index: usize) -> bool {
    bridges
        .get(index)
        .is_some_and(|bridge| bridge.username.is_some())
}

/// True when the client key exists, including an empty string.
#[must_use]
pub fn bridge_has_client_key(bridges: &[SavedBridge], index: usize) -> bool {
    bridges
        .get(index)
        .is_some_and(|bridge| bridge.client_key.is_some())
}

/// `IP: {ip}`, including the space after the colon. An empty IP stays `IP: `.
#[must_use]
pub fn location(ip: &str) -> String {
    format!("IP: {ip}")
}

/// Light controller name.
#[must_use]
pub fn light_name(manufacturer: &str, model: &str) -> String {
    format!("{manufacturer} {model}")
}

/// Entertainment name. The manufacturer string is empty, so the result starts with a space.
#[must_use]
pub fn entertainment_name(group: &str) -> String {
    format!(" {group}")
}

fn save_needed(saved: &SavedBridge, live: &LiveSession) -> (bool, bool) {
    let mut save = false;
    let mut entertainment = false;
    match &saved.username {
        Some(username) if username != &live.username => save = true,
        Some(_) => {}
        None => save = true,
    }
    match &saved.client_key {
        Some(key) if key != &live.client_key => {
            entertainment = true;
            save = true;
        }
        Some(_) => {}
        None => save = true,
    }
    (save, entertainment)
}

fn stored_after_save(saved: &SavedBridge, live: &LiveSession, entertainment: bool) -> SavedBridge {
    SavedBridge {
        ip: saved.ip.clone(),
        mac: saved.mac.clone(),
        username: Some(live.username.clone()),
        client_key: Some(live.client_key.clone()),
        autoconnect: Some(false),
        entertainment: Some(entertainment),
    }
}

/// Detector decision.
///
/// `findBridges` is not called. Bridge indexes other than 0 are ignored.
/// A changed client key is stored with entertainment true. A missing client key,
/// or a username change while the key matches, stores entertainment false.
/// The autoconnect assignment that would open a stream is commented out.
#[must_use]
pub fn detect(input: DetectInput<'_>) -> Detection {
    let Some(saved) = input.bridges.first() else {
        return Detection {
            considered_bridge: false,
            ip: String::new(),
            mac: String::new(),
            saved: None,
            use_entertainment: false,
            autoconnect: false,
            devices: Vec::new(),
        };
    };
    let ip = field_string(saved.ip.as_ref());
    let mac = field_string(saved.mac.as_ref());
    let Some(live) = input.session else {
        return Detection {
            considered_bridge: true,
            ip,
            mac,
            saved: None,
            use_entertainment: false,
            autoconnect: false,
            devices: Vec::new(),
        };
    };
    let (save, write_entertainment) = save_needed(saved, live);
    let stored = if save {
        stored_after_save(saved, live, write_entertainment)
    } else {
        saved.clone()
    };
    let use_entertainment = stored.entertainment.unwrap_or(false);
    let autoconnect = stored.autoconnect.unwrap_or(false);
    let location = location(&ip);
    let mut devices = Vec::new();
    if use_entertainment {
        for group in input.groups {
            if group.group_type == ENTERTAINMENT_GROUP {
                devices.push(Registered::Entertainment {
                    name: entertainment_name(&group.name),
                    location: location.clone(),
                    light_ids: group.light_ids.clone(),
                    active_mode: MODE_DISCONNECTED,
                });
            }
        }
    } else {
        for light in input.lights {
            if light.has_color {
                devices.push(Registered::Light {
                    name: light_name(&light.manufacturer, &light.model_id),
                    location: location.clone(),
                    version: light.version.clone(),
                    serial: light.unique_id.clone(),
                    id: light.id,
                });
            }
        }
    }
    Detection {
        considered_bridge: true,
        ip,
        mac,
        saved: save.then_some(stored),
        use_entertainment,
        autoconnect,
        devices,
    }
}

/// Light `PUT` path.
#[must_use]
pub fn light_uri(username: &str, light_id: i32) -> String {
    format!("/api/{username}/lights/{light_id}/state")
}

/// Group stream `PUT` path.
#[must_use]
pub fn stream_uri(username: &str, group_id: i32) -> String {
    format!("/api/{username}/groups/{group_id}")
}

/// `SetColor` for one light. Trim and the dark flag decide whether a body exists.
#[must_use]
pub fn light_send(input: LightInput<'_>) -> LightSend {
    let black = input.color.r == 0 && input.color.g == 0 && input.color.b == 0;
    if black && input.dark {
        return LightSend {
            called: false,
            put: None,
            dark: true,
        };
    }
    let dark = black;
    if !input.has_strategy {
        return LightSend {
            called: true,
            put: None,
            dark,
        };
    }
    let converted = to_xy_gamut(input.color, input.gamut);
    let mut xy = Some((clamp_unit(converted.xy.x), clamp_unit(converted.xy.y)));
    let mut bri = Some(round_bri(converted.brightness));
    let mut on = None;
    let turn_on_seen = input.state.on.unwrap_or(false);
    let turn_off_seen = input.state.on.unwrap_or(true);
    if !turn_on_seen && bri != Some(0) {
        on = Some(true);
    } else if bri == Some(0) && turn_off_seen {
        on = Some(false);
    }
    if input.state.colormode.as_deref() == Some("xy")
        && input.state.xy.is_some_and(|(x, y)| {
            xy.is_some_and(|(next_x, next_y)| float_equals(x, next_x) && float_equals(y, next_y))
        })
    {
        xy = None;
    }
    if input.state.bri.is_some() && input.state.bri == bri {
        bri = None;
    }
    if input.state.on.is_some() && input.state.on == on {
        on = None;
    }
    let transitiontime = Some(u16::from(LIGHT_TRANSITION));
    let put = if xy.is_none() && bri.is_none() && on.is_none() {
        None
    } else {
        Some(LightPut {
            uri: light_uri(input.username, input.light_id),
            xy,
            bri,
            on,
            transitiontime,
        })
    };
    LightSend {
        called: true,
        put,
        dark,
    }
}

/// Plain `DeviceUpdateMode` sends nothing.
#[must_use]
pub fn light_mode_commands() -> &'static [LightPut] {
    &[]
}

/// PSK bytes from a client key. Invalid digits stop that byte the way `strtol` does.
#[must_use]
pub fn client_key_psk(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut index = 0usize;
    let mut psk = Vec::new();
    while index < bytes.len() {
        let end = (index + 2).min(bytes.len());
        let mut value = 0u16;
        for byte in &bytes[index..end] {
            let digit = match byte {
                b'0'..=b'9' => u16::from(byte - b'0'),
                b'a'..=b'f' => u16::from(byte - b'a' + 10),
                b'A'..=b'F' => u16::from(byte - b'A' + 10),
                _ => break,
            };
            value = value * 16 + digit;
        }
        psk.push(u8::try_from(value).unwrap_or(0));
        index += 2;
    }
    psk
}

/// Stream start. An empty client key throws before the `PUT`.
///
/// # Errors
/// Returns [`PrepareError::ClientKey`] before a body is built when `client_key` is empty.
pub fn start_stream(
    username: &str,
    group_id: i32,
    client_key: &str,
) -> Result<StreamRequest, PrepareError> {
    if client_key.is_empty() {
        return Err(PrepareError::ClientKey);
    }
    Ok(StreamRequest {
        uri: stream_uri(username, group_id),
        active: true,
    })
}

/// Stream stop. This path does not check the client key.
#[must_use]
pub fn stop_stream(username: &str, group_id: i32) -> StreamRequest {
    StreamRequest {
        uri: stream_uri(username, group_id),
        active: false,
    }
}

/// Start reply. Only JSON `true` succeeds.
#[must_use]
pub const fn stream_start_accepted(active: Option<bool>) -> bool {
    matches!(active, Some(true))
}

/// Stop reply. Only JSON `false` succeeds. `true` is a failure.
#[must_use]
pub const fn stream_stop_accepted(active: Option<bool>) -> bool {
    matches!(active, Some(false))
}

/// Constructor plus `connect`. Both call `startStreaming`. `OpenRGB` then marks the stream connected
/// even when `connect` returns false.
///
/// # Errors
/// Returns [`PrepareError::ClientKey`] when a new stream has an empty client key.
/// No request is built in that case, and the controller stays disconnected.
pub fn connect_requests(
    username: &str,
    group_id: i32,
    client_key: &str,
    already_connected: bool,
) -> Result<Vec<StreamRequest>, PrepareError> {
    if already_connected {
        return Ok(Vec::new());
    }
    let request = start_stream(username, group_id, client_key)?;
    Ok(vec![request.clone(), request])
}

/// UDP port opened by `connect` after its own start call succeeds.
#[must_use]
pub const fn entertainment_udp_port(connect_start_ok: bool) -> Option<u16> {
    if connect_start_ok {
        Some(ENTERTAINMENT_PORT)
    } else {
        None
    }
}

/// `HueStream` datagram.
///
/// The color count must equal the light count. Each channel is stored in both the high and low bytes.
/// Light ids keep the low 16 bits of the native `int`.
///
/// # Errors
/// Returns [`PrepareError::Count`] before any byte is built when the slices differ in length.
pub fn entertainment_datagram(light_ids: &[i32], colors: &[Rgb8]) -> Result<Vec<u8>, PrepareError> {
    if light_ids.len() != colors.len() {
        return Err(PrepareError::Count);
    }
    let mut message =
        vec![0u8; ENTERTAINMENT_HEADER_SIZE + light_ids.len() * ENTERTAINMENT_LIGHT_SIZE];
    message[..9].copy_from_slice(b"HueStream");
    message[9] = 0x01;
    message[10] = 0x00;
    message[11] = 0x00;
    message[14] = 0x00;
    for (index, (id, color)) in light_ids.iter().zip(colors.iter()).enumerate() {
        let offset = ENTERTAINMENT_HEADER_SIZE + index * ENTERTAINMENT_LIGHT_SIZE;
        let bits = u32::from_le_bytes(id.to_le_bytes());
        message[offset] = 0x00;
        message[offset + 1] = u8::try_from((bits >> 8) & 0xFF).unwrap_or(0);
        message[offset + 2] = u8::try_from(bits & 0xFF).unwrap_or(0);
        message[offset + 3] = color.r;
        message[offset + 4] = color.r;
        message[offset + 5] = color.g;
        message[offset + 6] = color.g;
        message[offset + 7] = color.b;
        message[offset + 8] = color.b;
    }
    Ok(message)
}

/// Length passed to every `mbedtls_ssl_write`, including a short write that has already advanced.
/// The native pointer moves while this length stays at the original size.
#[must_use]
pub const fn entertainment_write_length(message_len: usize, _already_sent: usize) -> usize {
    message_len
}

/// Entertainment `SetColor`. A disconnected stream sends nothing.
///
/// # Errors
/// Returns [`PrepareError::Count`] before a datagram is built when the color count does not match.
pub fn entertainment_colors(
    connected: bool,
    light_ids: &[i32],
    colors: &[Rgb8],
) -> Result<Option<Vec<u8>>, PrepareError> {
    if !connected {
        return Ok(None);
    }
    entertainment_datagram(light_ids, colors).map(Some)
}

/// `DeviceUpdateLEDs` for entertainment. Mode 1 refreshes the keepalive timer and sends nothing.
///
/// # Errors
/// Returns [`PrepareError::Count`] before a datagram is built when Direct is active and the color count does not match.
pub fn entertainment_leds(
    active_mode: u8,
    connected: bool,
    light_ids: &[i32],
    colors: &[Rgb8],
) -> Result<Option<Vec<u8>>, PrepareError> {
    if active_mode != MODE_DIRECT {
        return Ok(None);
    }
    entertainment_colors(connected, light_ids, colors)
}

/// True when the keepalive would call `UpdateLEDs`. The comparison is greater-than, and this crate does not sleep.
#[must_use]
pub const fn keepalive_due(active_mode: u8, elapsed_ms: u64) -> bool {
    active_mode == MODE_DIRECT && elapsed_ms > KEEPALIVE_RESEND_AFTER_MS
}

/// `DeviceUpdateMode` for entertainment.
#[must_use]
pub fn entertainment_mode_change(
    self_index: usize,
    next_mode: u8,
    controllers: &[ControllerView<'_>],
) -> ModeChange {
    if next_mode == MODE_DIRECT {
        let disconnect_indexes = controllers
            .iter()
            .enumerate()
            .filter(|(index, controller)| {
                *index != self_index
                    && controller.description == ENTERTAINMENT_DESCRIPTION
                    && controller.mode == MODE_DIRECT
            })
            .map(|(index, _)| index)
            .collect();
        ModeChange {
            disconnect_indexes,
            connect: true,
            disconnect_self: false,
        }
    } else {
        ModeChange {
            disconnect_indexes: Vec::new(),
            connect: false,
            disconnect_self: true,
        }
    }
}

/// Submit every stream `PUT`. The count includes a request whose transfer failed.
pub fn apply_streams<B: HueHttp>(bus: &mut B, requests: &[StreamRequest]) -> usize {
    let mut attempts = 0usize;
    for request in requests {
        attempts += 1;
        let _ = bus.put_stream(request);
    }
    attempts
}

/// Submit a light `PUT` when one exists.
pub fn apply_light<B: HueHttp>(bus: &mut B, put: Option<&LightPut>) -> usize {
    if let Some(put) = put {
        let _ = bus.put_light(put);
        1
    } else {
        0
    }
}

/// Write one entertainment datagram. A transport error stops. A zero-length success also stops,
/// because the native loop would not advance.
pub fn apply_datagram<B: HueDatagram>(bus: &mut B, bytes: &[u8]) -> usize {
    match bus.write_datagram(bytes) {
        Err(_) | Ok(0) => 1,
        Ok(written) if written < bytes.len() => {
            let _ = entertainment_write_length(bytes.len(), written);
            let _ = bus.write_datagram(bytes);
            2
        }
        Ok(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        COLOR_NONE, COLOR_PER_LED, ControllerView, DESCRIPTION, DetectInput,
        ENTERTAINMENT_DESCRIPTION, ENTERTAINMENT_GROUP, ENTERTAINMENT_HEADER_SIZE,
        ENTERTAINMENT_PORT, FLAG_PER_LED, GAMUT_C, GAMUT_MAX, GroupInfo, KEEPALIVE_RESEND_AFTER_MS,
        LED_NAME, LIBRARY_DEFAULT_TRANSITION, LIGHT_TRANSITION, LightInfo, LightInput, LightState,
        LiveSession, MODE_DIRECT, MODE_DISCONNECTED, PrepareError, Registered, SETTINGS_KEY,
        STREAM_HOSTNAME, SavedBridge, ZONE_NAME, apply_datagram, apply_light, apply_streams,
        bridge_count, bridge_entertainment, bridge_has_client_key, client_key_psk,
        connect_requests, detect, entertainment_colors, entertainment_datagram, entertainment_leds,
        entertainment_mode_change, entertainment_name, entertainment_udp_port,
        entertainment_write_length, float_equals, keepalive_due, light_mode_commands, light_name,
        light_send, location, start_stream, stop_stream, stream_start_accepted,
        stream_stop_accepted, to_xy, to_xy_gamut,
    };
    use openrustygb_domain::Rgb8;

    fn bridge() -> SavedBridge {
        SavedBridge {
            ip: Some("192.0.2.20".to_owned()),
            mac: Some("00:11:22:33:44:55".to_owned()),
            username: Some("user".to_owned()),
            client_key: Some("ABCD".to_owned()),
            autoconnect: Some(true),
            entertainment: Some(true),
        }
    }

    fn live() -> LiveSession {
        LiveSession {
            username: "user".to_owned(),
            client_key: "ABCD".to_owned(),
        }
    }

    fn near(left: f32, right: f32) {
        assert!(float_equals(left, right), "{left} vs {right}");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn saved_bridge_zero_keeps_the_client_key_quirk() {
        assert_eq!(SETTINGS_KEY, "PhilipsHueDevices");
        assert_eq!(bridge_count(&[]), 0);
        let empty = detect(DetectInput {
            bridges: &[],
            session: Some(&live()),
            groups: &[],
            lights: &[],
        });
        assert!(!empty.considered_bridge);
        assert!(empty.devices.is_empty());
        let saved = bridge();
        let second = SavedBridge {
            ip: Some("198.51.100.8".to_owned()),
            ..saved.clone()
        };
        let missed = detect(DetectInput {
            bridges: &[saved.clone(), second],
            session: None,
            groups: &[],
            lights: &[],
        });
        assert!(missed.considered_bridge);
        assert!(missed.saved.is_none());
        assert!(missed.devices.is_empty());
        assert_eq!(missed.ip, "192.0.2.20");

        let changed_key = LiveSession {
            client_key: "FFFF".to_owned(),
            ..live()
        };
        let groups = [
            GroupInfo {
                id: 4,
                name: "Room".to_owned(),
                group_type: "Room".to_owned(),
                light_ids: vec![1],
            },
            GroupInfo {
                id: 7,
                name: "Desk".to_owned(),
                group_type: ENTERTAINMENT_GROUP.to_owned(),
                light_ids: vec![9, 10],
            },
        ];
        let lights = [LightInfo {
            id: 3,
            model_id: "LCT015".to_owned(),
            version: "1.50".to_owned(),
            manufacturer: "Signify".to_owned(),
            unique_id: "uid".to_owned(),
            has_color: true,
        }];
        let forced = detect(DetectInput {
            bridges: std::slice::from_ref(&saved),
            session: Some(&changed_key),
            groups: &groups,
            lights: &lights,
        });
        let stored = forced.saved.unwrap();
        assert_eq!(stored.entertainment, Some(true));
        assert_eq!(stored.autoconnect, Some(false));
        assert_eq!(stored.username.as_deref(), Some("user"));
        assert!(forced.use_entertainment);
        assert!(!forced.autoconnect);
        assert_eq!(forced.devices.len(), 1);
        match &forced.devices[0] {
            Registered::Entertainment {
                name,
                light_ids,
                active_mode,
                location,
            } => {
                assert_eq!(name, " Desk");
                assert_eq!(light_ids, &vec![9, 10]);
                assert_eq!(*active_mode, MODE_DISCONNECTED);
                assert_eq!(location, "IP: 192.0.2.20");
            }
            Registered::Light { .. } => panic!("entertainment group"),
        }

        let missing_key = SavedBridge {
            client_key: None,
            entertainment: Some(true),
            ..saved.clone()
        };
        let wiped = detect(DetectInput {
            bridges: &[missing_key],
            session: Some(&live()),
            groups: &groups,
            lights: &lights,
        });
        assert_eq!(wiped.saved.unwrap().entertainment, Some(false));
        assert!(!wiped.use_entertainment);
        match &wiped.devices[0] {
            Registered::Light {
                name, serial, id, ..
            } => {
                assert_eq!(name, "Signify LCT015");
                assert_eq!(serial, "uid");
                assert_eq!(*id, 3);
            }
            Registered::Entertainment { .. } => panic!("color light"),
        }
        let unchanged = detect(DetectInput {
            bridges: &[saved],
            session: Some(&live()),
            groups: &groups,
            lights: &lights,
        });
        assert!(unchanged.saved.is_none());
        assert!(unchanged.use_entertainment);
        assert!(bridge_has_client_key(&[bridge()], 0));
        assert!(!bridge_entertainment(&[], 0));
        assert_eq!(entertainment_name("Desk"), " Desk");
        assert_eq!(light_name("Signify", "LCT015"), "Signify LCT015");
        assert_eq!(location(""), "IP: ");
        assert_eq!(DESCRIPTION, "Philips Hue Device");
        assert_eq!(ZONE_NAME, LED_NAME);
    }

    #[test]
    #[allow(clippy::too_many_lines, clippy::excessive_precision)]
    fn xy_body_and_entertainment_frame() {
        let red = to_xy(Rgb8::new(255, 0, 0));
        near(red.xy.x, 0.700_606_23);
        near(red.xy.y, 0.299_301);
        near(red.brightness, 1.0);
        let clipped = to_xy_gamut(Rgb8::new(255, 0, 0), GAMUT_C);
        near(clipped.xy.x, 0.695_577_56);
        near(clipped.xy.y, 0.309_725_76);
        let black = to_xy_gamut(Rgb8::new(0, 0, 0), GAMUT_MAX);
        near(black.xy.x, 0.322_726_73);
        near(black.brightness, 0.0);
        let state = LightState {
            on: None,
            colormode: None,
            xy: None,
            bri: None,
        };
        let color = light_send(LightInput {
            dark: false,
            color: Rgb8::new(255, 0, 0),
            has_strategy: true,
            username: "user",
            light_id: 3,
            gamut: GAMUT_C,
            state: &state,
        });
        assert!(color.called);
        assert!(!color.dark);
        let put = color.put.unwrap();
        assert_eq!(put.uri, "/api/user/lights/3/state");
        assert_eq!(put.on, Some(true));
        assert_eq!(put.bri, Some(254));
        assert_eq!(put.transitiontime, Some(u16::from(LIGHT_TRANSITION)));
        assert_ne!(LIGHT_TRANSITION, LIBRARY_DEFAULT_TRANSITION);
        let again = light_send(LightInput {
            dark: false,
            color: Rgb8::new(0, 0, 0),
            ..color_input(&state)
        });
        assert!(again.called);
        assert!(again.dark);
        let dark_put = again.put.as_ref().unwrap();
        assert_eq!(dark_put.on, Some(false));
        assert_eq!(dark_put.bri, Some(0));
        let skipped = light_send(LightInput {
            dark: true,
            color: Rgb8::new(0, 0, 0),
            ..color_input(&state)
        });
        assert!(!skipped.called);
        assert!(skipped.put.is_none());
        let no_strategy = light_send(LightInput {
            has_strategy: false,
            ..color_input(&state)
        });
        assert!(no_strategy.called);
        assert!(no_strategy.put.is_none());
        assert!(light_mode_commands().is_empty());
        assert_eq!(FLAG_PER_LED, 1 << 5);
        assert_eq!(COLOR_PER_LED, 1);
        assert_eq!(COLOR_NONE, 0);

        let frame =
            entertainment_datagram(&[9, -1], &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(&frame[..9], b"HueStream");
        assert_eq!(frame[9], 0x01);
        assert_eq!(frame[ENTERTAINMENT_HEADER_SIZE], 0x00);
        assert_eq!(
            &frame[ENTERTAINMENT_HEADER_SIZE + 1..ENTERTAINMENT_HEADER_SIZE + 9],
            &[0x00, 9, 1, 1, 2, 2, 3, 3]
        );
        let second = ENTERTAINMENT_HEADER_SIZE + 9;
        assert_eq!(&frame[second + 1..second + 3], &[0xFF, 0xFF]);
        assert_eq!(entertainment_datagram(&[1], &[]), Err(PrepareError::Count));
        assert_eq!(
            entertainment_colors(false, &[1], &[Rgb8::new(1, 2, 3)]).unwrap(),
            None
        );
        assert!(
            entertainment_leds(MODE_DISCONNECTED, true, &[1], &[Rgb8::new(1, 2, 3)])
                .unwrap()
                .is_none()
        );
        assert_eq!(client_key_psk("ABG1"), vec![0xAB, 0x00]);
        assert!(client_key_psk("").is_empty());
        assert_eq!(start_stream("user", 7, ""), Err(PrepareError::ClientKey));
        let start = start_stream("user", 7, "AB").unwrap();
        assert!(start.active);
        assert_eq!(start.uri, "/api/user/groups/7");
        assert!(!stop_stream("user", 7).active);
        assert!(stream_start_accepted(Some(true)));
        assert!(!stream_start_accepted(Some(false)));
        assert!(stream_stop_accepted(Some(false)));
        assert!(!stream_stop_accepted(Some(true)));
        assert_eq!(connect_requests("user", 7, "AB", true).unwrap().len(), 0);
        assert_eq!(connect_requests("user", 7, "AB", false).unwrap().len(), 2);
        assert_eq!(entertainment_udp_port(true), Some(ENTERTAINMENT_PORT));
        assert_eq!(entertainment_udp_port(false), None);
        assert_eq!(STREAM_HOSTNAME, "localhost");
        assert_eq!(entertainment_write_length(frame.len(), 4), frame.len());
        assert!(!keepalive_due(MODE_DIRECT, KEEPALIVE_RESEND_AFTER_MS));
        assert!(keepalive_due(MODE_DIRECT, KEEPALIVE_RESEND_AFTER_MS + 1));
        assert!(!keepalive_due(
            MODE_DISCONNECTED,
            KEEPALIVE_RESEND_AFTER_MS + 1
        ));
        let views = [
            ControllerView {
                description: ENTERTAINMENT_DESCRIPTION,
                mode: MODE_DIRECT,
            },
            ControllerView {
                description: ENTERTAINMENT_DESCRIPTION,
                mode: MODE_DIRECT,
            },
            ControllerView {
                description: DESCRIPTION,
                mode: MODE_DIRECT,
            },
        ];
        let change = entertainment_mode_change(1, MODE_DIRECT, &views);
        assert_eq!(change.disconnect_indexes, vec![0]);
        assert!(change.connect);
        assert!(entertainment_mode_change(1, MODE_DISCONNECTED, &views).disconnect_self);
    }

    fn color_input(state: &LightState) -> LightInput<'_> {
        LightInput {
            dark: false,
            color: Rgb8::new(255, 0, 0),
            has_strategy: true,
            username: "user",
            light_id: 3,
            gamut: GAMUT_C,
            state,
        }
    }

    #[test]
    fn failed_start_still_attempts_the_second_put() {
        let requests = connect_requests("user", 7, "AB", false).unwrap();
        let mut http = Http {
            fail: true,
            streams: 0,
            lights: 0,
        };
        assert_eq!(apply_streams(&mut http, &requests), 2);
        assert_eq!(http.streams, 2);
        let state = LightState {
            on: None,
            colormode: None,
            xy: None,
            bri: None,
        };
        let send = light_send(color_input(&state));
        assert_eq!(apply_light(&mut http, send.put.as_ref()), 1);
        assert_eq!(http.lights, 1);
        assert_eq!(apply_light(&mut http, None), 0);
        let frame = entertainment_datagram(&[1], &[Rgb8::new(1, 2, 3)]).unwrap();
        let mut datagram = Datagram {
            fail: true,
            count: 0,
        };
        assert_eq!(apply_datagram(&mut datagram, &frame), 1);
        assert_eq!(datagram.count, 1);
    }

    struct Http {
        fail: bool,
        streams: usize,
        lights: usize,
    }

    impl super::HueHttp for Http {
        type Error = &'static str;

        fn put_stream(&mut self, request: &super::StreamRequest) -> Result<(), Self::Error> {
            assert!(request.active);
            self.streams += 1;
            if self.fail { Err("http") } else { Ok(()) }
        }

        fn put_light(&mut self, put: &super::LightPut) -> Result<(), Self::Error> {
            assert!(put.uri.contains("/lights/"));
            self.lights += 1;
            if self.fail { Err("http") } else { Ok(()) }
        }
    }

    struct Datagram {
        fail: bool,
        count: usize,
    }

    impl super::HueDatagram for Datagram {
        type Error = &'static str;

        fn write_datagram(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            assert!(bytes.starts_with(b"HueStream"));
            self.count += 1;
            if self.fail {
                Err("udp")
            } else {
                Ok(bytes.len())
            }
        }
    }
}
