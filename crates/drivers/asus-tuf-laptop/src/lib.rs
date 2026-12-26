//! ASUS TUF laptop keyboard (native `AsusTUFLaptopController`).
//!
//! Linux detection is the existence of one sysfs mode file. Linux lighting is
//! two text writes. Windows detection is a `WMI` product-name check plus
//! `ACPI` device type 2 and an `ATKACPI` handle. Windows lighting is
//! `DeviceIoControl` buffers. This crate does not open either transport.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Linux backlight directory.
pub const LINUX_BASE: &str = "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight";
/// Suffix joined by the Linux detector.
pub const LINUX_MODE_SUFFIX: &str = "/kbd_rgb_mode";
/// Suffix of the brightness file.
pub const LINUX_BRIGHTNESS_SUFFIX: &str = "/brightness";
/// Full Linux mode path. `access(F_OK)` on this path is the detector.
pub const LINUX_MODE_PATH: &str =
    "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/kbd_rgb_mode";
/// Full Linux brightness path.
pub const LINUX_BRIGHTNESS_PATH: &str =
    "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/brightness";

/// Linux brightness minimum.
pub const LINUX_BRIGHTNESS_MIN: u8 = 0;
/// Linux brightness maximum.
pub const LINUX_BRIGHTNESS_MAX: u8 = 3;
/// Linux brightness default.
pub const LINUX_BRIGHTNESS: u8 = 3;
/// Linux speed minimum.
pub const LINUX_SPEED_MIN: u8 = 0;
/// Linux speed maximum.
pub const LINUX_SPEED_MAX: u8 = 2;
/// Linux speed default.
pub const LINUX_SPEED: u8 = 1;

/// Direct is rewritten to static before the Linux write.
pub const LINUX_DIRECT: u8 = 4;

/// `ASUS_WMI_DEVID_KBD_BACKLIGHT`.
pub const WMI_DEVID_KBD_BACKLIGHT: u32 = 0x0005_0021;
/// `ASUS_WMI_DEVID_TUF_RGB_MODE`.
pub const WMI_DEVID_TUF_RGB_MODE: u32 = 0x0010_0056;
/// `ASUS_WMI_DEVID_TUF_RGB_STATE`.
pub const WMI_DEVID_TUF_RGB_STATE: u32 = 0x0010_0057;
/// `ASUS_WMI_DEVID_FAN_BOOST_MODE`.
pub const WMI_DEVID_FAN_BOOST: u32 = 0x0011_0018;
/// Declared throttle policy id. No controller method writes it.
pub const WMI_DEVID_THROTTLE_THERMAL: u32 = 0x0012_0075;

/// Slow keyboard speed.
pub const WMI_SPEED_SLOW: u8 = 0xE1;
/// Normal keyboard speed. Also the fallback for every speed other than 1 and 3.
pub const WMI_SPEED_NORMAL: u8 = 0xEB;
/// Fast keyboard speed.
pub const WMI_SPEED_FAST: u8 = 0xF5;
/// Windows UI speed minimum.
pub const WMI_SPEED_MIN: u8 = 1;
/// Windows UI speed maximum.
pub const WMI_SPEED_MAX: u8 = 3;

/// Windows static mode.
pub const WMI_MODE_STATIC: u8 = 0x00;
/// Windows breathing mode.
pub const WMI_MODE_BREATHING: u8 = 0x01;
/// Windows color-cycle mode.
pub const WMI_MODE_COLOR_CYCLE: u8 = 0x02;
/// Windows strobing mode.
pub const WMI_MODE_STROBING: u8 = 0x0A;

/// Runtime mode magic.
pub const WMI_MAGIC_USE: u8 = 0xB3;
/// Firmware-save mode magic.
pub const WMI_MAGIC_SAVE: u8 = 0xB4;

/// Windows brightness minimum.
pub const WMI_BRIGHTNESS_MIN: u8 = 0;
/// Windows brightness maximum and default.
pub const WMI_BRIGHTNESS_MAX: u8 = 3;

/// Fan mode normal.
pub const FAN_NORMAL: i32 = 0;
/// Fan mode turbo.
pub const FAN_TURBO: i32 = 1;
/// Fan mode silent.
pub const FAN_SILENT: i32 = 2;

/// Boot bit in the power-state flags accepted by [`wmi_power_state`].
pub const POWER_BOOT: u8 = 1;
/// Awake bit.
pub const POWER_AWAKE: u8 = 1 << 1;
/// Sleep bit.
pub const POWER_SLEEP: u8 = 1 << 2;
/// Shutdown bit.
pub const POWER_SHUTDOWN: u8 = 1 << 3;
/// Save bit. This is the persistent power-state write.
pub const POWER_SAVE: u8 = 1 << 4;

/// `DeviceIoControl` code `0x22240C`.
pub const IOCTL_ATK: u32 = 0x0022_240C;
/// `DEVS`, decimal `1398162756`.
pub const METHOD_DEVS: u32 = 0x5356_4544;
/// `DSTS`, decimal `1398035268`.
pub const METHOD_DSTS: u32 = 0x5354_5344;

/// `RPC_E_CHANGED_MODE`. `CoInitializeEx` still continues after this code.
pub const COINIT_CHANGED_MODE: i32 = i32::from_le_bytes(0x8001_0106_u32.to_le_bytes());

/// `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;

/// Device name on both platforms.
pub const NAME: &str = "ASUS TUF Laptop Keyboard";
/// Vendor string.
pub const VENDOR: &str = "ASUS";
/// Linux description.
pub const LINUX_DESCRIPTION: &str = "Asus TUF Device";
/// Windows description.
pub const WMI_DESCRIPTION: &str = "WMI Device";
/// Windows location. The source spells this as `\\\\.\\ATKACPI`.
pub const WMI_LOCATION: &str = "\\\\.\\ATKACPI";
/// Zone name.
pub const ZONE_NAME: &str = "Keyboard Backlight zone";
/// LED name.
pub const LED_NAME: &str = "Keyboard Backlight LED";
/// Substring required in `Win32_ComputerSystemProduct.Name`.
pub const WMI_NAME_NEEDLE: &str = "TUF Gaming";

/// One UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Mode value stored on the controller. Linux Direct is 4 until the write rewrites it.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Speed minimum. Zero when the mode has no speed flag.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Speed default. Zero when the mode has no speed flag.
    pub speed: u8,
}

/// Linux mode, speed, brightness, and color before the Direct rewrite.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinuxRequest {
    /// UI mode value.
    pub mode: u8,
    /// UI speed. Written only when the wire mode is breathing or spectrum cycle.
    pub speed: u8,
    /// Brightness byte. It is not clamped.
    pub brightness: u8,
    /// Color. Spectrum cycle still stores this, because the update reads `colors[0]`.
    pub color: Rgb8,
}

/// Two Linux sysfs bodies. Neither string has a trailing newline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxUpdate {
    /// `save mode red green blue speed`.
    pub mode_text: String,
    /// Decimal brightness.
    pub brightness_text: String,
    /// True when the first field is `1`.
    pub saves: bool,
}

/// Words passed to `setMode` after the speed and save switches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeWords {
    /// `save_val | (mode << 8) | (red << 16) | (green << 24)`.
    pub high: u32,
    /// `blue | (speed_val << 8)`.
    pub low: u32,
    /// `0xB3` or `0xB4`.
    pub save_magic: u8,
    /// Wire speed after the switch.
    pub speed_wire: u8,
}

/// One `ATKACPI` input buffer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ioctl {
    /// Control code.
    pub code: u32,
    /// `DEVS` or `DSTS`.
    pub command: u32,
    /// Payload size in bytes.
    pub data_size: u32,
    /// Little-endian dwords that follow the 8-byte header.
    pub payload: Vec<u8>,
}

/// One setup-api node from `checkWMIType`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceNode<'a> {
    /// `SPDRP_ENUMERATOR_NAME`. Compared exactly, before the instance id is uppercased.
    pub enumerator: &'a str,
    /// Device instance id.
    pub instance_id: &'a str,
}

/// Rejected before a Linux sysfs body is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The mode value is not in the Linux UI list.
    Mode,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Mode => "ASUS TUF Laptop Linux mode is not registered",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Linux sysfs. A failed write does not stop the brightness write.
pub trait LinuxSysfs {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// Write one file body.
    ///
    /// # Errors
    /// Returns the file error. The other file is still attempted.
    fn write_text(&mut self, path: &str, text: &str) -> Result<(), Self::Error>;
}

/// `ATKACPI` ioctl. A failed buffer does not stop the next buffer.
pub trait AtkAcpi {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// Submit one control buffer.
    ///
    /// # Errors
    /// Returns the device error. Later buffers are still submitted.
    fn device_io(&mut self, ioctl: &Ioctl) -> Result<(), Self::Error>;
}

const fn linux_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u8,
    speed_max: u8,
    speed: u8,
) -> ModeSpec {
    let bright = (flags & FLAG_BRIGHTNESS) != 0;
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: if bright { LINUX_BRIGHTNESS_MIN } else { 0 },
        brightness_max: if bright { LINUX_BRIGHTNESS_MAX } else { 0 },
        brightness: if bright { LINUX_BRIGHTNESS } else { 0 },
        speed_min,
        speed_max,
        speed,
    }
}

const fn wmi_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u8,
    speed_max: u8,
    speed: u8,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags: flags | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        color_mode,
        brightness_min: WMI_BRIGHTNESS_MIN,
        brightness_max: WMI_BRIGHTNESS_MAX,
        brightness: WMI_BRIGHTNESS_MAX,
        speed_min,
        speed_max,
        speed,
    }
}

/// Linux UI modes. The header says save is absent. Non-direct updates still write save `1`.
pub const LINUX_MODES: [ModeSpec; 5] = [
    linux_row(
        "Direct",
        LINUX_DIRECT,
        FLAG_PER_LED | FLAG_BRIGHTNESS,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    linux_row(
        "Static",
        0,
        FLAG_PER_LED | FLAG_BRIGHTNESS,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    linux_row(
        "Breathing",
        1,
        FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS,
        COLOR_PER_LED,
        LINUX_SPEED_MIN,
        LINUX_SPEED_MAX,
        LINUX_SPEED,
    ),
    linux_row(
        "Spectrum Cycle",
        2,
        FLAG_SPEED | FLAG_BRIGHTNESS,
        COLOR_NONE,
        LINUX_SPEED_MIN,
        LINUX_SPEED_MAX,
        LINUX_SPEED,
    ),
    linux_row(
        "Flashing",
        0x0A,
        FLAG_PER_LED | FLAG_BRIGHTNESS,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
];

/// Windows UI modes. Each row has manual save. There is no Direct mode.
pub const WMI_MODES: [ModeSpec; 4] = [
    wmi_row(
        "Static",
        WMI_MODE_STATIC,
        FLAG_PER_LED,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    wmi_row(
        "Breathing",
        WMI_MODE_BREATHING,
        FLAG_PER_LED | FLAG_SPEED,
        COLOR_PER_LED,
        WMI_SPEED_MIN,
        WMI_SPEED_MAX,
        2,
    ),
    wmi_row(
        "Color Cycle",
        WMI_MODE_COLOR_CYCLE,
        FLAG_SPEED,
        COLOR_NONE,
        WMI_SPEED_MIN,
        WMI_SPEED_MAX,
        2,
    ),
    wmi_row(
        "Strobing",
        WMI_MODE_STROBING,
        FLAG_PER_LED,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
];

fn named<'a>(modes: &'a [ModeSpec], name: &str) -> Option<&'a ModeSpec> {
    modes.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// Linux UI mode. `spectrum-cycle` matches `Spectrum Cycle`.
#[must_use]
pub fn linux_mode(name: &str) -> Option<&'static ModeSpec> {
    named(&LINUX_MODES, name)
}

/// Windows UI mode. `color-cycle` matches `Color Cycle`.
#[must_use]
pub fn wmi_mode(name: &str) -> Option<&'static ModeSpec> {
    named(&WMI_MODES, name)
}

/// Linux detector. Any non-zero `access` result, including a missing file, is absent.
#[must_use]
pub const fn linux_detect(mode_file_exists: bool) -> bool {
    mode_file_exists
}

/// `checkWMIType`. The first `ACPI` hit wins. Type 1 is `ATK0100`. Type 2 is the exact `PNP0C14` id.
#[must_use]
pub fn wmi_type(setup_failed: bool, nodes: &[DeviceNode<'_>]) -> i32 {
    if setup_failed {
        return 0;
    }
    for node in nodes {
        if node.enumerator != "ACPI" {
            continue;
        }
        let instance = node.instance_id.to_ascii_uppercase();
        if instance.contains("ACPI\\ATK0100") {
            return 1;
        }
        if instance == "ACPI\\PNP0C14\\ATK" {
            return 2;
        }
    }
    0
}

/// Windows detector, through `checkAndCreate`.
///
/// `query_status == 0` fails. Any other status continues. The product list must
/// contain exactly one name, and that name must contain `TUF Gaming`.
/// `CoInitializeEx` fails only when the code is negative and is not
/// [`COINIT_CHANGED_MODE`]. The `WMI` type must be 2. `INVALID_HANDLE_VALUE`
/// fails. A null handle is accepted here and is rejected later by the ioctl.
#[must_use]
pub fn windows_detect(
    query_status: i32,
    names: &[&str],
    coinit: i32,
    setup_failed: bool,
    nodes: &[DeviceNode<'_>],
    handle_invalid: bool,
) -> bool {
    if query_status == 0 || names.len() != 1 || !names[0].contains(WMI_NAME_NEEDLE) {
        return false;
    }
    if coinit < 0 && coinit != COINIT_CHANGED_MODE {
        return false;
    }
    wmi_type(setup_failed, nodes) == 2 && !handle_invalid
}

/// True when `deviceControl` will call `DeviceIoControl`. A null handle skips it.
#[must_use]
pub const fn ioctl_attempted(handle_null: bool, handle_invalid: bool) -> bool {
    !handle_null && !handle_invalid
}

/// Linux `DeviceUpdateLEDs` text.
///
/// # Errors
/// Returns [`PrepareError::Mode`] before either string is built when `mode` is not a Linux UI value.
pub fn linux_update(request: LinuxRequest) -> Result<LinuxUpdate, PrepareError> {
    if !LINUX_MODES.iter().any(|spec| spec.value == request.mode) {
        return Err(PrepareError::Mode);
    }
    let mut wire = request.mode;
    let mut save = 1u8;
    if wire == LINUX_DIRECT {
        wire = 0;
        save = 0;
    }
    let speed = if wire == 1 || wire == 2 {
        request.speed
    } else {
        0
    };
    Ok(LinuxUpdate {
        mode_text: format!(
            "{save} {wire} {} {} {} {speed}",
            request.color.r, request.color.g, request.color.b
        ),
        brightness_text: format!("{}", request.brightness),
        saves: save == 1,
    })
}

/// Map a `setMode` speed argument. `1` is slow, `3` is fast, and every other byte is normal.
#[must_use]
pub const fn wmi_speed_wire(speed: u8) -> u8 {
    match speed {
        1 => WMI_SPEED_SLOW,
        3 => WMI_SPEED_FAST,
        _ => WMI_SPEED_NORMAL,
    }
}

/// Speed byte the RGB controller passes into `setMode`.
///
/// Modes without the speed flag pass [`WMI_SPEED_NORMAL`] (`0xEB`), not UI speed 2.
#[must_use]
pub const fn wmi_rgb_speed(has_speed: bool, ui_speed: u8) -> u8 {
    if has_speed {
        ui_speed
    } else {
        WMI_SPEED_NORMAL
    }
}

/// `setMode` high and low dwords.
#[must_use]
pub fn wmi_mode_words(color: Rgb8, mode: u8, speed: u8, save: bool) -> ModeWords {
    let speed_wire = wmi_speed_wire(speed);
    let save_magic = if save { WMI_MAGIC_SAVE } else { WMI_MAGIC_USE };
    ModeWords {
        high: u32::from(save_magic)
            | (u32::from(mode) << 8)
            | (u32::from(color.r) << 16)
            | (u32::from(color.g) << 24),
        low: u32::from(color.b) | (u32::from(speed_wire) << 8),
        save_magic,
        speed_wire,
    }
}

/// Brightness argument. The comment says this form persistently sets brightness.
/// The mask is `0x7F`, not the two bits named in the comment.
#[must_use]
pub fn wmi_brightness_param(brightness: u8) -> u32 {
    u32::from(0x80 | (brightness & 0x7F))
}

/// Lowest seven bits of a backlight status dword. A failed read stays 0.
#[must_use]
pub const fn wmi_brightness_level(status: i32) -> u8 {
    status.to_le_bytes()[0] & 0x7F
}

/// `getBrightness`. `None` is a failed `getStatus`, which leaves the local status at 0.
#[must_use]
pub const fn read_brightness(status: Option<i32>) -> u8 {
    match status {
        Some(status) => wmi_brightness_level(status),
        None => 0,
    }
}

/// Power-state dword. The base `0xBD` is always present.
#[must_use]
pub const fn wmi_power_state(flags: u8) -> u32 {
    let mut state = 0xBD;
    if (flags & POWER_BOOT) != 0 {
        state |= 0x03 << 16;
    }
    if (flags & POWER_AWAKE) != 0 {
        state |= 0x0C << 16;
    }
    if (flags & POWER_SLEEP) != 0 {
        state |= 0x30 << 16;
    }
    if (flags & POWER_SHUTDOWN) != 0 {
        state |= 0xC0 << 16;
    }
    if (flags & POWER_SAVE) != 0 {
        state |= 0x01 << 8;
    }
    state
}

fn dword_bytes(count: usize) -> u32 {
    match u32::try_from(count) {
        Ok(count) => count.saturating_mul(4),
        Err(_) => u32::MAX,
    }
}

fn ioctl(command: u32, words: &[u32]) -> Ioctl {
    let mut payload = Vec::new();
    for word in words {
        payload.extend(word.to_le_bytes());
    }
    Ioctl {
        code: IOCTL_ATK,
        command,
        data_size: dword_bytes(words.len()),
        payload,
    }
}

/// `DEVS` buffer. The 8-byte header is the command and the payload size.
#[must_use]
pub fn devs_ioctl(words: &[u32]) -> Ioctl {
    ioctl(METHOD_DEVS, words)
}

/// `DSTS` buffer.
#[must_use]
pub fn dsts_ioctl(words: &[u32]) -> Ioctl {
    ioctl(METHOD_DSTS, words)
}

/// `setMode` buffer. `speed` is the RGB-controller argument, before the wire switch.
#[must_use]
pub fn wmi_mode_ioctl(color: Rgb8, mode: u8, speed: u8, save: bool) -> Ioctl {
    let words = wmi_mode_words(color, mode, speed, save);
    devs_ioctl(&[WMI_DEVID_TUF_RGB_MODE, words.high, words.low])
}

/// `setBrightness` buffer.
#[must_use]
pub fn wmi_brightness_ioctl(brightness: u8) -> Ioctl {
    devs_ioctl(&[WMI_DEVID_KBD_BACKLIGHT, wmi_brightness_param(brightness)])
}

/// `DeviceUpdateLEDs`: mode magic `0xB3`, no brightness buffer.
#[must_use]
pub fn wmi_update_leds(mode: u8, has_speed: bool, ui_speed: u8, color: Rgb8) -> Ioctl {
    wmi_mode_ioctl(color, mode, wmi_rgb_speed(has_speed, ui_speed), false)
}

/// `DeviceUpdateMode`: persistent brightness, then mode magic `0xB3`.
#[must_use]
pub fn wmi_update_mode(
    mode: u8,
    has_speed: bool,
    ui_speed: u8,
    brightness: u8,
    color: Rgb8,
) -> Vec<Ioctl> {
    vec![
        wmi_brightness_ioctl(brightness),
        wmi_update_leds(mode, has_speed, ui_speed, color),
    ]
}

/// `DeviceSaveMode`: mode magic `0xB4` and no brightness buffer.
#[must_use]
pub fn wmi_save_mode(mode: u8, has_speed: bool, ui_speed: u8, color: Rgb8) -> Ioctl {
    wmi_mode_ioctl(color, mode, wmi_rgb_speed(has_speed, ui_speed), true)
}

/// `setPowerState` buffer.
#[must_use]
pub fn wmi_power_ioctl(flags: u8) -> Ioctl {
    devs_ioctl(&[WMI_DEVID_TUF_RGB_STATE, wmi_power_state(flags)])
}

/// `setFanMode` buffer. The mode integer is not validated.
#[must_use]
pub fn wmi_fan_ioctl(mode: i32) -> Ioctl {
    devs_ioctl(&[WMI_DEVID_FAN_BOOST, u32::from_le_bytes(mode.to_le_bytes())])
}

/// `deviceControl` result. A closed handle does not read the output word.
#[must_use]
pub const fn control_accepted(
    handle_null: bool,
    handle_invalid: bool,
    ioctl_ok: bool,
    out_len: usize,
    out_word: i32,
) -> bool {
    if !ioctl_attempted(handle_null, handle_invalid) || !ioctl_ok {
        return false;
    }
    let word = if out_len < 4 { 0 } else { out_word };
    word == 1
}

/// `getStatus`. Failure leaves the caller output unchanged, so this returns `None`.
/// A short success becomes 0.
#[must_use]
pub const fn read_status(
    handle_null: bool,
    handle_invalid: bool,
    ioctl_ok: bool,
    out_len: usize,
    out_word: i32,
) -> Option<i32> {
    if !ioctl_attempted(handle_null, handle_invalid) || !ioctl_ok {
        return None;
    }
    Some(if out_len < 4 { 0 } else { out_word })
}

/// `getStatusExtended` copy.
///
/// The native destination is not cleared. Only the returned prefix is replaced,
/// and three little-endian dwords are then read, including any untouched tail.
#[must_use]
pub fn copy_status_extended(previous: [u8; 12], returned: &[u8]) -> [i32; 3] {
    let mut buffer = previous;
    let length = returned.len().min(buffer.len());
    buffer[..length].copy_from_slice(&returned[..length]);
    let mut words = [0i32; 3];
    for (index, word) in words.iter_mut().enumerate() {
        let start = index * 4;
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&buffer[start..start + 4]);
        *word = i32::from_le_bytes(bytes);
    }
    words
}

/// Write both Linux files. The count includes a file whose write failed.
pub fn apply_linux<B: LinuxSysfs>(bus: &mut B, update: &LinuxUpdate) -> usize {
    let mut attempts = 0usize;
    attempts += 1;
    let _ = bus.write_text(LINUX_MODE_PATH, &update.mode_text);
    attempts += 1;
    let _ = bus.write_text(LINUX_BRIGHTNESS_PATH, &update.brightness_text);
    attempts
}

/// Submit every ioctl. The count includes a buffer whose transfer failed.
pub fn apply_ioctls<B: AtkAcpi>(bus: &mut B, packets: &[Ioctl]) -> usize {
    let mut attempts = 0usize;
    for packet in packets {
        attempts += 1;
        let _ = bus.device_io(packet);
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        COINIT_CHANGED_MODE, COLOR_NONE, DeviceNode, FAN_NORMAL, FAN_SILENT, FAN_TURBO,
        FLAG_BRIGHTNESS, FLAG_MANUAL_SAVE, FLAG_PER_LED, FLAG_SPEED, IOCTL_ATK, LED_NAME,
        LINUX_BASE, LINUX_BRIGHTNESS, LINUX_BRIGHTNESS_MAX, LINUX_BRIGHTNESS_MIN,
        LINUX_BRIGHTNESS_PATH, LINUX_BRIGHTNESS_SUFFIX, LINUX_DESCRIPTION, LINUX_DIRECT,
        LINUX_MODE_PATH, LINUX_MODE_SUFFIX, LINUX_MODES, LINUX_SPEED, LINUX_SPEED_MAX,
        LINUX_SPEED_MIN, LinuxRequest, METHOD_DEVS, METHOD_DSTS, NAME, POWER_AWAKE, POWER_BOOT,
        POWER_SAVE, POWER_SHUTDOWN, POWER_SLEEP, PrepareError, VENDOR, WMI_BRIGHTNESS_MAX,
        WMI_DESCRIPTION, WMI_DEVID_FAN_BOOST, WMI_DEVID_KBD_BACKLIGHT, WMI_DEVID_THROTTLE_THERMAL,
        WMI_DEVID_TUF_RGB_MODE, WMI_DEVID_TUF_RGB_STATE, WMI_LOCATION, WMI_MAGIC_SAVE,
        WMI_MAGIC_USE, WMI_MODE_COLOR_CYCLE, WMI_MODE_STROBING, WMI_MODES, WMI_SPEED_FAST,
        WMI_SPEED_NORMAL, WMI_SPEED_SLOW, ZONE_NAME, apply_ioctls, apply_linux, control_accepted,
        copy_status_extended, linux_detect, linux_mode, linux_update, read_brightness, read_status,
        windows_detect, wmi_brightness_ioctl, wmi_brightness_level, wmi_brightness_param,
        wmi_fan_ioctl, wmi_mode, wmi_mode_words, wmi_power_ioctl, wmi_power_state, wmi_save_mode,
        wmi_speed_wire, wmi_type, wmi_update_leds, wmi_update_mode,
    };
    use openrustygb_domain::Rgb8;

    fn request(mode: u8, speed: u8, brightness: u8, color: Rgb8) -> LinuxRequest {
        LinuxRequest {
            mode,
            speed,
            brightness,
            color,
        }
    }

    fn dword(payload: &[u8], index: usize) -> u32 {
        let start = index * 4;
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&payload[start..start + 4]);
        u32::from_le_bytes(bytes)
    }

    #[test]
    fn linux_file_and_windows_name_identity() {
        assert_eq!(format!("{LINUX_BASE}{LINUX_MODE_SUFFIX}"), LINUX_MODE_PATH);
        assert_eq!(
            format!("{LINUX_BASE}{LINUX_BRIGHTNESS_SUFFIX}"),
            LINUX_BRIGHTNESS_PATH
        );
        assert!(LINUX_MODE_PATH.contains("asus::kbd_backlight"));
        assert!(linux_detect(true));
        assert!(!linux_detect(false));
        assert_eq!(LINUX_MODES.len(), 5);
        assert_eq!(linux_mode("direct").unwrap().value, LINUX_DIRECT);
        assert_eq!(linux_mode("spectrum-cycle").unwrap().color_mode, COLOR_NONE);
        assert_eq!(linux_mode("flashing").unwrap().value, 0x0A);
        let breathing = linux_mode("breathing").unwrap();
        assert_eq!(
            (breathing.speed_min, breathing.speed_max, breathing.speed),
            (LINUX_SPEED_MIN, LINUX_SPEED_MAX, LINUX_SPEED)
        );
        assert_eq!(
            (
                breathing.brightness_min,
                breathing.brightness_max,
                breathing.brightness
            ),
            (LINUX_BRIGHTNESS_MIN, LINUX_BRIGHTNESS_MAX, LINUX_BRIGHTNESS)
        );
        assert_eq!(breathing.flags, FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS);
        assert!(linux_mode("strobing").is_none());
        assert_eq!(NAME, "ASUS TUF Laptop Keyboard");
        assert_eq!(VENDOR, "ASUS");
        assert_eq!(LINUX_DESCRIPTION, "Asus TUF Device");
        assert_eq!(ZONE_NAME, "Keyboard Backlight zone");
        assert_eq!(LED_NAME, "Keyboard Backlight LED");
    }

    #[test]
    fn windows_product_name_and_acpi_type() {
        let pnp = [DeviceNode {
            enumerator: "ACPI",
            instance_id: "acpi\\pnp0c14\\atk",
        }];
        assert_eq!(wmi_type(false, &pnp), 2);
        assert_eq!(wmi_type(true, &pnp), 0);
        let earlier = [
            DeviceNode {
                enumerator: "ACPI",
                instance_id: "xxacpi\\atk0100yy",
            },
            DeviceNode {
                enumerator: "ACPI",
                instance_id: "ACPI\\PNP0C14\\ATK",
            },
        ];
        assert_eq!(wmi_type(false, &earlier), 1);
        assert_eq!(
            wmi_type(
                false,
                &[DeviceNode {
                    enumerator: "acpi",
                    instance_id: "ACPI\\PNP0C14\\ATK",
                }]
            ),
            0
        );
        assert_eq!(
            wmi_type(
                false,
                &[DeviceNode {
                    enumerator: "ACPI",
                    instance_id: "ACPI\\PNP0C14\\ATK\\EXTRA",
                }]
            ),
            0
        );
        assert!(windows_detect(
            -1,
            &["TUF Gaming A15"],
            COINIT_CHANGED_MODE,
            false,
            &pnp,
            false
        ));
        assert!(!windows_detect(
            0,
            &["TUF Gaming A15"],
            0,
            false,
            &pnp,
            false
        ));
        assert!(!windows_detect(
            1,
            &["TUF Gaming", "other"],
            0,
            false,
            &pnp,
            false
        ));
        assert!(!windows_detect(1, &["TUF"], 0, false, &pnp, false));
        assert!(!windows_detect(1, &["tuf gaming"], 0, false, &pnp, false));
        assert!(!windows_detect(
            1,
            &["TUF Gaming A15"],
            -1,
            false,
            &pnp,
            false
        ));
        assert!(!windows_detect(
            1,
            &["TUF Gaming A15"],
            0,
            false,
            &earlier,
            false
        ));
        assert!(!windows_detect(
            1,
            &["TUF Gaming A15"],
            0,
            false,
            &pnp,
            true
        ));
    }

    #[test]
    fn windows_modes_and_method_ids() {
        assert_eq!(WMI_MODES.len(), 4);
        assert!(wmi_mode("direct").is_none());
        assert_eq!(wmi_mode("color-cycle").unwrap().value, WMI_MODE_COLOR_CYCLE);
        assert_eq!(wmi_mode("strobing").unwrap().value, WMI_MODE_STROBING);
        let cycle = wmi_mode("color-cycle").unwrap();
        assert_eq!(cycle.flags & FLAG_MANUAL_SAVE, FLAG_MANUAL_SAVE);
        assert_eq!(cycle.color_mode, COLOR_NONE);
        assert_eq!(cycle.speed, 2);
        assert_eq!(cycle.brightness, WMI_BRIGHTNESS_MAX);
        assert_eq!(WMI_DESCRIPTION, "WMI Device");
        assert_eq!(WMI_LOCATION, "\\\\.\\ATKACPI");
        assert_eq!(METHOD_DEVS, 1_398_162_756);
        assert_eq!(METHOD_DSTS, 1_398_035_268);
        assert_eq!(IOCTL_ATK, 0x0022_240C);
        assert_ne!(WMI_DEVID_THROTTLE_THERMAL, WMI_DEVID_FAN_BOOST);
    }

    #[test]
    fn mode_text_keeps_save_bit_and_windows_magic() {
        let color = Rgb8::new(9, 8, 7);
        let direct = linux_update(request(LINUX_DIRECT, 2, 3, color)).unwrap();
        assert_eq!(direct.mode_text, "0 0 9 8 7 0");
        assert_eq!(direct.brightness_text, "3");
        assert!(!direct.saves);
        let static_mode = linux_update(request(0, 2, 4, color)).unwrap();
        assert_eq!(static_mode.mode_text, "1 0 9 8 7 0");
        assert!(static_mode.saves);
        assert_eq!(
            linux_update(request(1, 2, 0, color)).unwrap().mode_text,
            "1 1 9 8 7 2"
        );
        assert_eq!(
            linux_update(request(2, 0, 255, color)).unwrap().mode_text,
            "1 2 9 8 7 0"
        );
        assert_eq!(
            linux_update(request(2, 0, 255, color))
                .unwrap()
                .brightness_text,
            "255"
        );
        assert_eq!(
            linux_update(request(0x0A, 1, 1, color)).unwrap().mode_text,
            "1 10 9 8 7 0"
        );
        assert_eq!(
            linux_update(request(3, 0, 0, color)),
            Err(PrepareError::Mode)
        );
        assert_eq!(linux_mode("spectrum-cycle").unwrap().color_mode, COLOR_NONE);

        assert_eq!(wmi_speed_wire(1), WMI_SPEED_SLOW);
        assert_eq!(wmi_speed_wire(2), WMI_SPEED_NORMAL);
        assert_eq!(wmi_speed_wire(3), WMI_SPEED_FAST);
        assert_eq!(wmi_speed_wire(0), WMI_SPEED_NORMAL);
        assert_eq!(wmi_speed_wire(0xEB), WMI_SPEED_NORMAL);
        let static_words = wmi_mode_words(color, 0, 0xEB, false);
        assert_eq!(static_words.save_magic, WMI_MAGIC_USE);
        assert_eq!(static_words.speed_wire, WMI_SPEED_NORMAL);
        assert_eq!(static_words.high, 0x0809_00B3);
        assert_eq!(static_words.low, 0x0000_EB07);
        let breathing = wmi_mode_words(color, 1, 1, false);
        assert_eq!(breathing.high, 0x0809_01B3);
        assert_eq!(breathing.low, 0x0000_E107);
        let saved = wmi_mode_words(color, 1, 3, true);
        assert_eq!(saved.save_magic, WMI_MAGIC_SAVE);
        assert_eq!(saved.high, 0x0809_01B4);
        assert_eq!(saved.low, 0x0000_F507);
        assert_eq!(wmi_brightness_param(3), 0x83);
        assert_eq!(wmi_brightness_param(0xFF), 0xFF);
        assert_eq!(wmi_brightness_param(0x80), 0x80);
        assert_eq!(wmi_brightness_level(0x83), 0x03);
        assert_eq!(wmi_brightness_level(0x1FF), 0x7F);
        assert_eq!(wmi_brightness_level(-1), 0x7F);
        assert_eq!(read_brightness(None), 0);
        assert_eq!(wmi_power_state(0), 0xBD);
        assert_eq!(
            wmi_power_state(POWER_BOOT | POWER_AWAKE | POWER_SLEEP | POWER_SHUTDOWN | POWER_SAVE),
            0x00FF_01BD
        );
        assert_eq!(wmi_power_state(POWER_SAVE), 0x1BD);

        let leds = wmi_update_leds(0, false, 2, color);
        assert_eq!(dword(&leds.payload, 0), WMI_DEVID_TUF_RGB_MODE);
        assert_eq!(dword(&leds.payload, 1), 0x0809_00B3);
        assert_eq!(leds.data_size, 12);
        let update = wmi_update_mode(1, true, 1, 3, color);
        assert_eq!(dword(&update[0].payload, 0), WMI_DEVID_KBD_BACKLIGHT);
        assert_eq!(dword(&update[0].payload, 1), 0x83);
        assert_eq!(
            dword(&update[1].payload, 1) & 0xFF,
            u32::from(WMI_MAGIC_USE)
        );
        let save = wmi_save_mode(1, true, 3, color);
        assert_eq!(dword(&save.payload, 1) & 0xFF, u32::from(WMI_MAGIC_SAVE));
        assert_eq!(save.payload.len(), 12);
        let power = wmi_power_ioctl(POWER_BOOT);
        assert_eq!(dword(&power.payload, 0), WMI_DEVID_TUF_RGB_STATE);
        assert_eq!(dword(&power.payload, 1), 0x3_00BD);
        let fan = wmi_fan_ioctl(-1);
        assert_eq!(dword(&fan.payload, 0), WMI_DEVID_FAN_BOOST);
        assert_eq!(dword(&fan.payload, 1), 0xFFFF_FFFF);
        assert_eq!(wmi_fan_ioctl(FAN_NORMAL).payload[4], 0);
        assert_eq!(dword(&wmi_fan_ioctl(FAN_TURBO).payload, 1), 1);
        assert_eq!(dword(&wmi_fan_ioctl(FAN_SILENT).payload, 1), 2);
        assert!(!control_accepted(true, false, true, 4, 1));
        assert!(!control_accepted(false, true, true, 4, 1));
        assert!(!control_accepted(false, false, false, 4, 1));
        assert!(!control_accepted(false, false, true, 2, 1));
        assert!(control_accepted(false, false, true, 4, 1));
        assert_eq!(read_status(true, false, true, 4, 9), None);
        assert_eq!(read_status(false, false, true, 2, 9), Some(0));
        assert_eq!(read_status(false, false, true, 4, 9), Some(9));
        let extended = copy_status_extended([0xFF; 12], &[1, 2, 3, 4]);
        assert_eq!(extended, [0x0403_0201, -1, -1]);
        assert_eq!(wmi_brightness_ioctl(3).code, IOCTL_ATK);
    }

    #[test]
    fn failed_write_still_attempts_the_rest() {
        let update = linux_update(request(1, 1, 2, Rgb8::new(1, 2, 3))).unwrap();
        let mut files = Files {
            fail: true,
            count: 0,
        };
        assert_eq!(apply_linux(&mut files, &update), 2);
        assert_eq!(files.count, 2);
        let packets = wmi_update_mode(WMI_MODE_COLOR_CYCLE, true, 2, 1, Rgb8::new(4, 5, 6));
        let mut device = Device {
            fail: true,
            count: 0,
        };
        assert_eq!(apply_ioctls(&mut device, &packets), 2);
        assert_eq!(device.count, 2);
        assert_eq!(packets[1].command, METHOD_DEVS);
    }

    struct Files {
        fail: bool,
        count: usize,
    }

    impl super::LinuxSysfs for Files {
        type Error = &'static str;

        fn write_text(&mut self, path: &str, text: &str) -> Result<(), Self::Error> {
            assert!(path == LINUX_MODE_PATH || path == LINUX_BRIGHTNESS_PATH);
            assert!(!text.is_empty());
            assert!(!text.ends_with('\n'));
            self.count += 1;
            if self.fail { Err("io") } else { Ok(()) }
        }
    }

    struct Device {
        fail: bool,
        count: usize,
    }

    impl super::AtkAcpi for Device {
        type Error = &'static str;

        fn device_io(&mut self, ioctl: &super::Ioctl) -> Result<(), Self::Error> {
            assert_eq!(ioctl.code, IOCTL_ATK);
            assert_eq!(ioctl.command, METHOD_DEVS);
            self.count += 1;
            if self.fail { Err("io") } else { Ok(()) }
        }
    }
}
