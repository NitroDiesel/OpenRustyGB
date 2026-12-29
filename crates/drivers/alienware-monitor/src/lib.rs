#![forbid(unsafe_code)]

pub mod aw3226q;

/// The AW3226Q has logo and power zones, without the number zone.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] = &[(
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: 0x1020,
        interface_number: None,
        usage_page: Some(DECLARED_USAGE_PAGE),
        usage: Some(DECLARED_USAGE),
    },
    "Alienware AW3226Q",
)];

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const VENDOR_ID: u16 = 0x187C;
pub const AW3225QF_PRODUCT_ID: u16 = 0x1013;
pub const AW3423DWF_PRODUCT_ID: u16 = 0x100E;
/// Native `ALIENWARE_USAGE_PAGE`. `REGISTER_HID_DETECTOR` does not filter on it.
pub const DECLARED_USAGE_PAGE: u16 = 0xFFDA;
/// Native `ALIENWARE_USAGE`. `REGISTER_HID_DETECTOR` does not filter on it.
pub const DECLARED_USAGE: u16 = 0x00DA;

pub const AW3225_REPORT_LEN: usize = 65;
pub const AW3423_INIT_REPORT_LEN: usize = 5;
pub const AW3423_CONTROL_LEN: usize = 192;
pub const AW3423_REPORT_LEN: usize = AW3423_CONTROL_LEN + 1;
pub const CHALLENGE_LEN: usize = 17;
pub const KEY_LEN: usize = 8;
pub const LED_COUNT: usize = 3;

pub const LED_LOGO: u8 = 0x01;
pub const LED_NUMBER: u8 = 0x02;
pub const LED_POWER: u8 = 0x08;
pub const LED_ALL: u8 = 0x0B;
pub const LED_IDS: [u8; LED_COUNT] = [LED_LOGO, LED_NUMBER, LED_POWER];
pub const ZONE_NAMES: [&str; LED_COUNT] = ["Logo", "Number", "Power Button"];

pub const AW3225QF_REPORT_DELAY: Duration = Duration::from_millis(50);
pub const AW3423DWF_COLOR_DELAY: Duration = Duration::from_millis(200);
pub const AW3225QF_SERIAL: &str = "";

const CHECKSUM_SEED: u8 = 110;
const COLOR_TAIL: u8 = 0x64;
const VENDOR: &str = "Alienware";

pub const OEM_KEY: [u8; 12] = [
    0xF5, 0x3F, 0xC1, 0x39, 0x44, 0x3A, 0x31, 0x79, 0x0D, 0xB1, 0x82, 0x76,
];
pub const BASE_SYN_KEY: [u8; KEY_LEN] = base_syn_key();

pub const AW3225QF_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: AW3225QF_PRODUCT_ID,
    interface_number: None,
    usage_page: None,
    usage: None,
};

pub const AW3423DWF_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: AW3423DWF_PRODUCT_ID,
    interface_number: None,
    usage_page: None,
    usage: None,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Aw3225Qf,
    Aw3423Dwf,
}

const MODELS: [(HidDeviceMatch, Model); 2] = [
    (AW3225QF_MATCH, Model::Aw3225Qf),
    (AW3423DWF_MATCH, Model::Aw3423Dwf),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { expected, actual } = self;
        write!(
            f,
            "Alienware direct update requires {expected} colors, got {actual}"
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidLedIndex(pub usize);

impl fmt::Display for InvalidLedIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Alienware LED index {} is outside 0..{LED_COUNT}",
            self.0
        )
    }
}

impl std::error::Error for InvalidLedIndex {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Aw3423Step {
    Init,
    Login,
    Color,
}

impl fmt::Display for Aw3423Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Init => "init",
            Self::Login => "login",
            Self::Color => "color",
        })
    }
}

#[derive(Debug)]
pub enum Aw3423Error<E> {
    Transport {
        step: Aw3423Step,
        source: ExactWriteError<E>,
    },
}

impl<E: fmt::Display> fmt::Display for Aw3423Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport { step, source } => {
                write!(f, "AW3423DWF {step} report failed: {source}")
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Aw3423Error<E> {}

#[derive(Debug)]
pub enum DirectSendError<E> {
    Colors(InvalidColorCount),
    Transport(Aw3423Error<E>),
}

impl<E: fmt::Display> fmt::Display for DirectSendError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colors(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "{error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DirectSendError<E> {}

#[derive(Debug)]
pub enum Aw3225DirectError<E> {
    Colors(InvalidColorCount),
    Transport(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for Aw3225DirectError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colors(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "{error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Aw3225DirectError<E> {}

/// `hid_get_input_report` of a fixed-size input report.
///
/// This is not [`openrustygb_driver_api::InputReader`] (`hid_read`) and not
/// [`openrustygb_driver_api::FeatureReader`] (`hid_get_feature_report`).
pub trait GetInputReport<const N: usize> {
    type Error: std::error::Error + Send + Sync + 'static;

    /// # Errors
    ///
    /// Returns the transport error when the control transfer fails.
    fn get_input_report(&mut self, report: &mut [u8; N]) -> Result<usize, Self::Error>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectTargets {
    All(Rgb8),
    PerLed([Rgb8; LED_COUNT]),
}

impl DirectTargets {
    /// # Errors
    ///
    /// Returns [`InvalidColorCount`] unless `colors` has length [`LED_COUNT`].
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        let actual = colors.len();
        let colors: [Rgb8; LED_COUNT] = colors.try_into().map_err(|_| InvalidColorCount {
            expected: LED_COUNT,
            actual,
        })?;
        if colors[0] == colors[1] && colors[1] == colors[2] {
            Ok(Self::All(colors[0]))
        } else {
            Ok(Self::PerLed(colors))
        }
    }

    /// Native `DeviceUpdateZoneLEDs` ignores the zone and resends every LED.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidColorCount`] unless `colors` has length [`LED_COUNT`].
    pub fn for_zone(colors: &[Rgb8], _zone: usize) -> Result<Self, InvalidColorCount> {
        Self::new(colors)
    }

    #[must_use]
    pub fn entries(self) -> Vec<(u8, Rgb8)> {
        match self {
            Self::All(color) => vec![(LED_ALL, color)],
            Self::PerLed(colors) => LED_IDS.into_iter().zip(colors).collect(),
        }
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    MODELS
        .into_iter()
        .find_map(|(matcher, model)| matcher.matches(endpoint).then_some(model))
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    let (name, text) = match model {
        Model::Aw3225Qf => ("Alienware AW3225QF", "Alienware Monitor"),
        Model::Aw3423Dwf => ("Alienware AW3423DWF", "Alienware AW3423DWF Monitor Device"),
    };
    ControllerDescription {
        name: name.into(),
        vendor: VENDOR.into(),
        description: text.into(),
        device_type: DeviceType::Monitor,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: ZONE_NAMES.into_iter().map(Into::into).collect(),
        led_names: ZONE_NAMES.into_iter().map(Into::into).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[must_use]
pub fn hid_location(path: &str) -> String {
    format!("HID: {path}")
}

#[must_use]
pub const fn companion_byte(led_id: u8) -> u8 {
    match led_id {
        LED_LOGO => 0xF6,
        LED_NUMBER => 0xF5,
        LED_POWER => 0xFF,
        _ => 0xFC,
    }
}

/// # Errors
///
/// Returns [`InvalidLedIndex`] when `index` is outside the three native zones.
pub fn single_led_id(index: usize) -> Result<u8, InvalidLedIndex> {
    LED_IDS.get(index).copied().ok_or(InvalidLedIndex(index))
}

#[must_use]
pub fn checksum_aw3225qf(packet: &[u8; AW3225_REPORT_LEN]) -> u8 {
    packet[5..=13]
        .iter()
        .copied()
        .fold(CHECKSUM_SEED, |checksum, byte| checksum ^ byte)
}

#[must_use]
pub fn aw3225qf_init_reports() -> [OutputReport<AW3225_REPORT_LEN>; 3] {
    let mut open = [0xFF; AW3225_REPORT_LEN];
    open[0] = 0x00;
    open[1] = 0x95;
    open[2] = 0x00;
    open[3] = 0x00;
    open[4] = 0x00;

    let mut select = [0xFF; AW3225_REPORT_LEN];
    select[..13].copy_from_slice(&[
        0x00, 0x92, 0x37, 0x08, 0x00, 0x51, 0x85, 0x01, 0xFE, 0x03, 0x00, 0x06, 0x40,
    ]);

    let mut commit = [0x00; AW3225_REPORT_LEN];
    commit[1] = 0x93;
    commit[2] = 0x37;
    commit[3] = 0x12;

    [
        OutputReport::from_array(open),
        OutputReport::from_array(select),
        OutputReport::from_array(commit),
    ]
}

#[must_use]
pub fn aw3225qf_color_report(led_id: u8, color: Rgb8) -> OutputReport<AW3225_REPORT_LEN> {
    let mut packet = [0xFF; AW3225_REPORT_LEN];
    packet[0] = 0x00;
    packet[1] = 0x92;
    packet[2] = 0x37;
    packet[3] = 0x0A;
    packet[4] = 0x00;
    packet[5] = 0x51;
    packet[6] = 0x87;
    packet[7] = 0xD0;
    packet[8] = 0x04;
    packet[9] = led_id;
    packet[10] = color.r;
    packet[11] = color.g;
    packet[12] = color.b;
    packet[13] = COLOR_TAIL;
    packet[14] = checksum_aw3225qf(&packet);
    OutputReport::from_array(packet)
}

/// # Errors
///
/// Returns [`InvalidLedIndex`] when `index` is outside the three native zones.
pub fn aw3225qf_single_led_report(
    index: usize,
    color: Rgb8,
) -> Result<OutputReport<AW3225_REPORT_LEN>, InvalidLedIndex> {
    Ok(aw3225qf_color_report(single_led_id(index)?, color))
}

/// Sends the constructor's three initialization reports.
///
/// Each successful report is followed by the native 50ms delay. A failed write
/// stops the sequence without that delay; native ignores `hid_write` and still sleeps.
///
/// # Errors
///
/// Returns the first transport or short-write error and sends no later report.
pub fn send_aw3225qf_init<W>(writer: &mut W) -> Result<(), ExactWriteError<W::Error>>
where
    W: OutputWriter<AW3225_REPORT_LEN>,
{
    for report in &aw3225qf_init_reports() {
        write_exact(writer, report)?;
        thread::sleep(AW3225QF_REPORT_DELAY);
    }
    Ok(())
}

/// Sends one color report and waits the native 50ms.
///
/// # Errors
///
/// Returns a transport or short-write error. The delay runs only after a full write.
pub fn send_aw3225qf_color<W>(
    writer: &mut W,
    led_id: u8,
    color: Rgb8,
) -> Result<(), ExactWriteError<W::Error>>
where
    W: OutputWriter<AW3225_REPORT_LEN>,
{
    write_exact(writer, &aw3225qf_color_report(led_id, color))?;
    thread::sleep(AW3225QF_REPORT_DELAY);
    Ok(())
}

/// # Errors
///
/// Returns [`Aw3225DirectError::Colors`] for the wrong color count, or the first
/// transport error without sending later LED reports.
pub fn send_aw3225qf_direct<W>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Aw3225DirectError<W::Error>>
where
    W: OutputWriter<AW3225_REPORT_LEN>,
{
    for (led_id, color) in DirectTargets::new(colors)
        .map_err(Aw3225DirectError::Colors)?
        .entries()
    {
        send_aw3225qf_color(writer, led_id, color).map_err(Aw3225DirectError::Transport)?;
    }
    Ok(())
}

/// # Errors
///
/// Same as [`send_aw3225qf_direct`]. The zone index is ignored.
pub fn send_aw3225qf_zone<W>(
    writer: &mut W,
    zone: usize,
    colors: &[Rgb8],
) -> Result<(), Aw3225DirectError<W::Error>>
where
    W: OutputWriter<AW3225_REPORT_LEN>,
{
    let _ = zone;
    send_aw3225qf_direct(writer, colors)
}

const fn base_syn_key() -> [u8; KEY_LEN] {
    let mut syn_key = [0u8; KEY_LEN];
    let mut sk_idx = 0usize;
    let mut ok_idx = 0usize;
    while ok_idx < OEM_KEY.len() && sk_idx < KEY_LEN {
        let head = OEM_KEY[ok_idx];
        let sub_len = ((head & 1) + ((head & 0x10) >> 4)) as usize;
        let mut sub_index = 0usize;
        while sub_index < sub_len && sk_idx < KEY_LEN {
            let next = ok_idx + 1;
            if next >= OEM_KEY.len() {
                return syn_key;
            }
            syn_key[sk_idx] = OEM_KEY[next] ^ OEM_KEY[ok_idx];
            ok_idx = next;
            sk_idx += 1;
            sub_index += 1;
        }
        ok_idx += 1;
    }
    syn_key
}

#[must_use]
pub fn challenge_from_input_report(report: &[u8; AW3423_REPORT_LEN]) -> [u8; CHALLENGE_LEN] {
    let mut payload = [0u8; CHALLENGE_LEN];
    payload.copy_from_slice(&report[1..=CHALLENGE_LEN]);
    payload
}

/// Ports `GenerateKey` for the 17-byte slice native keeps from `hid_get_input_report`.
///
/// Even parity xors `response[idx]` into the copied second half, matching the
/// native index rather than `idx + 8`.
#[must_use]
pub fn generate_key(response: &[u8; CHALLENGE_LEN]) -> [u8; KEY_LEN] {
    let mut syn_key = BASE_SYN_KEY;
    let mixed = u16::from(response[15]) | (u16::from(response[0]) << 8);
    let parity_odd = mixed.count_ones() % 2 != 0;
    let mut mixed_bytes = [0u8; KEY_LEN];
    if parity_odd {
        let end = KEY_LEN.min(response.len());
        mixed_bytes[..end].copy_from_slice(&response[..end]);
        if response.len() > 14 {
            let idx = usize::from(response[14] & 0x07);
            // Native compares `idx + 8` with `(unsigned char)response.size()`.
            // This slice is 17 bytes, so that cast is the length.
            let shifted = idx.saturating_add(KEY_LEN);
            if idx < end && shifted < response.len() {
                mixed_bytes[idx] ^= response[shifted];
            }
        }
    } else {
        let start = KEY_LEN.min(response.len());
        let end = response.len().min(start.saturating_add(KEY_LEN));
        let len = end - start;
        mixed_bytes[..len].copy_from_slice(&response[start..end]);
        if response.len() > 6 {
            let idx = usize::from(response[6] & 0x07);
            if idx < response.len() && idx < len {
                mixed_bytes[idx] ^= response[idx];
            }
        }
    }
    for (slot, byte) in syn_key.iter_mut().zip(mixed_bytes) {
        *slot ^= byte;
    }
    syn_key
}

#[must_use]
pub fn aw3423_init_report() -> OutputReport<AW3423_INIT_REPORT_LEN> {
    OutputReport::from_array([0x00, 0x40, 0xE1, 0x01, 0x00])
}

#[must_use]
pub fn aw3423_login_report(key: [u8; KEY_LEN]) -> OutputReport<AW3423_REPORT_LEN> {
    let mut data = [0u8; AW3423_CONTROL_LEN];
    data[0] = 0x40;
    data[1] = 0xE1;
    data[2] = 0x02;
    data[64..64 + KEY_LEN].copy_from_slice(&key);
    prefixed_report(&data)
}

#[must_use]
pub fn aw3423_color_report(led_id: u8, color: Rgb8) -> OutputReport<AW3423_REPORT_LEN> {
    let mut data = [0u8; AW3423_CONTROL_LEN];
    data[0] = 0x40;
    data[1] = 0xC6;
    data[6] = 0x0A;
    data[8] = 0x6E;
    data[10] = 0x82;
    data[64] = 0x51;
    data[65] = 0x87;
    data[66] = 0xD0;
    data[67] = 0x04;
    data[68] = led_id;
    data[69] = color.r;
    data[70] = color.g;
    data[71] = color.b;
    data[72] = COLOR_TAIL;
    data[73] = companion_byte(led_id);
    prefixed_report(&data)
}

fn prefixed_report(data: &[u8; AW3423_CONTROL_LEN]) -> OutputReport<AW3423_REPORT_LEN> {
    let mut report = [0u8; AW3423_REPORT_LEN];
    report[1..].copy_from_slice(data);
    OutputReport::from_array(report)
}

fn read_challenge<R>(reader: &mut R) -> [u8; CHALLENGE_LEN]
where
    R: GetInputReport<AW3423_REPORT_LEN>,
{
    let mut report = [0u8; AW3423_REPORT_LEN];
    match reader.get_input_report(&mut report) {
        Ok(_) | Err(_) => {}
    }
    challenge_from_input_report(&report)
}

/// Performs native `SendColor`: login, then the 192-byte color command, then 200ms.
///
/// A failed `hid_get_input_report` is ignored and the pre-zeroed buffer is used.
/// Output failures stop the sequence. Native ignores `hid_write` and still sleeps.
///
/// # Errors
///
/// Returns the first transport or short-write error.
pub fn send_aw3423_color<IO, E>(io: &mut IO, led_id: u8, color: Rgb8) -> Result<(), Aw3423Error<E>>
where
    IO: OutputWriter<AW3423_INIT_REPORT_LEN, Error = E>
        + OutputWriter<AW3423_REPORT_LEN, Error = E>
        + GetInputReport<AW3423_REPORT_LEN, Error = E>,
{
    write_exact(io, &aw3423_init_report()).map_err(|source| Aw3423Error::Transport {
        step: Aw3423Step::Init,
        source,
    })?;
    let login = aw3423_login_report(generate_key(&read_challenge(io)));
    write_exact(io, &login).map_err(|source| Aw3423Error::Transport {
        step: Aw3423Step::Login,
        source,
    })?;
    write_exact(io, &aw3423_color_report(led_id, color)).map_err(|source| {
        Aw3423Error::Transport {
            step: Aw3423Step::Color,
            source,
        }
    })?;
    thread::sleep(AW3423DWF_COLOR_DELAY);
    Ok(())
}

/// # Errors
///
/// Returns [`DirectSendError::Colors`] before any write, or the first color-send error.
pub fn send_aw3423_direct<IO, E>(io: &mut IO, colors: &[Rgb8]) -> Result<(), DirectSendError<E>>
where
    IO: OutputWriter<AW3423_INIT_REPORT_LEN, Error = E>
        + OutputWriter<AW3423_REPORT_LEN, Error = E>
        + GetInputReport<AW3423_REPORT_LEN, Error = E>,
{
    for (led_id, color) in DirectTargets::new(colors)
        .map_err(DirectSendError::Colors)?
        .entries()
    {
        send_aw3423_color(io, led_id, color).map_err(DirectSendError::Transport)?;
    }
    Ok(())
}

/// # Errors
///
/// Same as [`send_aw3423_direct`]. The zone index is ignored.
pub fn send_aw3423_zone<IO, E>(
    io: &mut IO,
    zone: usize,
    colors: &[Rgb8],
) -> Result<(), DirectSendError<E>>
where
    IO: OutputWriter<AW3423_INIT_REPORT_LEN, Error = E>
        + OutputWriter<AW3423_REPORT_LEN, Error = E>
        + GetInputReport<AW3423_REPORT_LEN, Error = E>,
{
    let _ = zone;
    send_aw3423_direct(io, colors)
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"alienware-monitor-test"[..]),
            vendor,
            product,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[derive(Debug, Default)]
    struct Aw3225Log {
        reports: Vec<[u8; AW3225_REPORT_LEN]>,
        short_at: Option<usize>,
    }

    impl OutputWriter<AW3225_REPORT_LEN> for Aw3225Log {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<AW3225_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            if self.short_at == Some(self.reports.len()) {
                return Ok(0);
            }
            self.reports.push(*report.as_bytes());
            Ok(AW3225_REPORT_LEN)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum LongKind {
        Login,
        Color,
    }

    #[derive(Debug)]
    enum Aw3423Write {
        Init([u8; AW3423_INIT_REPORT_LEN]),
        Long(LongKind, [u8; AW3423_REPORT_LEN]),
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    enum Aw3423Fault {
        #[default]
        None,
        Read,
        Init,
        Login,
        Color,
    }

    #[derive(Debug)]
    struct Aw3423Log {
        writes: Vec<Aw3423Write>,
        challenge: [u8; AW3423_REPORT_LEN],
        fault: Aw3423Fault,
    }

    impl Default for Aw3423Log {
        fn default() -> Self {
            Self {
                writes: Vec::new(),
                challenge: [0; AW3423_REPORT_LEN],
                fault: Aw3423Fault::None,
            }
        }
    }

    impl OutputWriter<AW3423_INIT_REPORT_LEN> for Aw3423Log {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<AW3423_INIT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            if self.fault == Aw3423Fault::Init {
                return Err(io::Error::other("init"));
            }
            self.writes.push(Aw3423Write::Init(*report.as_bytes()));
            Ok(AW3423_INIT_REPORT_LEN)
        }
    }

    impl OutputWriter<AW3423_REPORT_LEN> for Aw3423Log {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<AW3423_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            let bytes = *report.as_bytes();
            let kind = if bytes[2] == 0xE1 {
                if self.fault == Aw3423Fault::Login {
                    return Err(io::Error::other("login"));
                }
                LongKind::Login
            } else if self.fault == Aw3423Fault::Color {
                return Err(io::Error::other("color"));
            } else {
                LongKind::Color
            };
            self.writes.push(Aw3423Write::Long(kind, bytes));
            Ok(AW3423_REPORT_LEN)
        }
    }

    impl GetInputReport<AW3423_REPORT_LEN> for Aw3423Log {
        type Error = io::Error;

        fn get_input_report(
            &mut self,
            report: &mut [u8; AW3423_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            if self.fault == Aw3423Fault::Read {
                return Err(io::Error::other("read"));
            }
            *report = self.challenge;
            Ok(AW3423_REPORT_LEN)
        }
    }

    fn odd_challenge() -> [u8; CHALLENGE_LEN] {
        [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD,
            0x02, 0x01, 0xEE,
        ]
    }

    #[test]
    fn detector_matches_vid_pid_only_and_keeps_declared_usage() {
        assert_eq!(DECLARED_USAGE_PAGE, 0xFFDA);
        assert_eq!(DECLARED_USAGE, 0x00DA);
        assert_eq!(AW3225QF_MATCH.usage_page, None);
        assert_eq!(AW3225QF_MATCH.usage, None);
        assert_eq!(AW3225QF_MATCH.interface_number, None);
        assert_eq!(
            match_model(&endpoint(
                VENDOR_ID,
                AW3225QF_PRODUCT_ID,
                -1,
                0x0001,
                0x0000
            )),
            Some(Model::Aw3225Qf)
        );
        assert_eq!(
            match_model(&endpoint(VENDOR_ID, AW3225QF_PRODUCT_ID, 2, 0xFFDA, 0x00DA)),
            Some(Model::Aw3225Qf)
        );
        assert_eq!(
            match_model(&endpoint(VENDOR_ID, AW3423DWF_PRODUCT_ID, 0, 0, 0)),
            Some(Model::Aw3423Dwf)
        );
        assert_eq!(
            match_model(&endpoint(
                VENDOR_ID,
                0x100F,
                0,
                DECLARED_USAGE_PAGE,
                DECLARED_USAGE
            )),
            None
        );
        assert_eq!(
            match_model(&endpoint(
                0x187D,
                AW3225QF_PRODUCT_ID,
                0,
                DECLARED_USAGE_PAGE,
                DECLARED_USAGE
            )),
            None
        );
    }

    #[test]
    fn descriptions_preserve_names_direct_mode_and_three_zones() {
        let aw3225 = description(Model::Aw3225Qf);
        assert_eq!(aw3225.name, "Alienware AW3225QF");
        assert_eq!(aw3225.description, "Alienware Monitor");
        assert_eq!(aw3225.vendor, "Alienware");
        assert_eq!(aw3225.device_type, DeviceType::Monitor);
        assert_eq!(aw3225.zone_names, ZONE_NAMES);
        assert_eq!(aw3225.led_names, ZONE_NAMES);
        assert_eq!(aw3225.modes.len(), 1);
        assert_eq!(aw3225.modes[0].name, "Direct");
        assert_eq!(aw3225.modes[0].value, 0);
        assert_eq!(aw3225.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(aw3225.modes[0].speed, None);
        assert_eq!(aw3225.modes[0].brightness, None);
        assert!(
            aw3225
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            aw3225
                .capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(
            !aw3225
                .capabilities
                .contains(ControllerCapabilities::EFFECTS)
        );
        assert!(
            !aw3225
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );

        let aw3423 = description(Model::Aw3423Dwf);
        assert_eq!(aw3423.name, "Alienware AW3423DWF");
        assert_eq!(aw3423.description, "Alienware AW3423DWF Monitor Device");
        assert_eq!(aw3423.zone_names, aw3225.zone_names);
        assert_eq!(aw3423.modes, aw3225.modes);
        assert_eq!(AW3225QF_SERIAL, "");
        assert_eq!(hid_location("\\\\?\\hid#vid"), "HID: \\\\?\\hid#vid");
        assert_eq!(LED_IDS, [0x01, 0x02, 0x08]);
        assert_eq!(LED_ALL, 0x0B);
    }

    #[test]
    fn aw3225qf_init_reports_match_native_fill_patterns() {
        let reports = aw3225qf_init_reports();
        let mut open = [0xFF; AW3225_REPORT_LEN];
        open[0] = 0x00;
        open[1] = 0x95;
        open[2] = 0x00;
        open[3] = 0x00;
        open[4] = 0x00;
        assert_eq!(reports[0].as_bytes(), &open);

        let mut select = [0xFF; AW3225_REPORT_LEN];
        select[..13].copy_from_slice(&[
            0x00, 0x92, 0x37, 0x08, 0x00, 0x51, 0x85, 0x01, 0xFE, 0x03, 0x00, 0x06, 0x40,
        ]);
        assert_eq!(reports[1].as_bytes(), &select);

        let mut commit = [0x00; AW3225_REPORT_LEN];
        commit[1] = 0x93;
        commit[2] = 0x37;
        commit[3] = 0x12;
        assert_eq!(reports[2].as_bytes(), &commit);
        assert_eq!(AW3225QF_REPORT_DELAY, Duration::from_millis(50));
    }

    #[test]
    fn aw3225qf_color_checksum_and_tail_are_exact() {
        let logo = aw3225qf_color_report(LED_LOGO, Rgb8::new(0x11, 0x22, 0x33));
        let mut expected = [0xFF; AW3225_REPORT_LEN];
        expected[..15].copy_from_slice(&[
            0x00, 0x92, 0x37, 0x0A, 0x00, 0x51, 0x87, 0xD0, 0x04, 0x01, 0x11, 0x22, 0x33, 0x64,
            0x09,
        ]);
        assert_eq!(logo.as_bytes(), &expected);
        assert_eq!(checksum_aw3225qf(logo.as_bytes()), 0x09);

        let all = aw3225qf_color_report(LED_ALL, Rgb8::new(0xFF, 0xFF, 0xFF));
        assert_eq!(all.as_bytes()[9], LED_ALL);
        assert_eq!(all.as_bytes()[14], 0xFC);
        assert!(all.as_bytes()[15..].iter().all(|byte| *byte == 0xFF));

        let power = aw3225qf_color_report(LED_POWER, Rgb8::new(0, 0, 0));
        assert_eq!(power.as_bytes()[9], 0x08);
        assert_eq!(power.as_bytes()[10..14], [0x00, 0x00, 0x00, 0x64]);
        assert_eq!(power.as_bytes()[14], 0x00);
    }

    #[test]
    fn direct_targets_collapse_equal_colors_and_ignore_zone() {
        let same = [Rgb8::new(1, 2, 3); 3];
        assert!(matches!(
            DirectTargets::new(&same),
            Ok(DirectTargets::All(color)) if color == Rgb8::new(1, 2, 3)
        ));
        assert_eq!(
            DirectTargets::for_zone(&same, 99),
            DirectTargets::new(&same)
        );

        let split = [Rgb8::new(1, 0, 0), Rgb8::new(0, 1, 0), Rgb8::new(0, 0, 1)];
        assert_eq!(DirectTargets::new(&split), Ok(DirectTargets::PerLed(split)));
        assert_eq!(
            DirectTargets::new(&split[..2]),
            Err(InvalidColorCount {
                expected: 3,
                actual: 2,
            })
        );
        assert_eq!(single_led_id(0), Ok(LED_LOGO));
        assert_eq!(single_led_id(1), Ok(LED_NUMBER));
        assert_eq!(single_led_id(2), Ok(LED_POWER));
        assert_eq!(single_led_id(3), Err(InvalidLedIndex(3)));
        assert!(matches!(
            aw3225qf_single_led_report(2, Rgb8::BLACK),
            Ok(report) if report.as_bytes()[9] == LED_POWER
        ));
    }

    #[test]
    fn direct_sends_use_native_led_ids_and_ignore_zone() {
        let split = [Rgb8::new(1, 0, 0), Rgb8::new(0, 1, 0), Rgb8::new(0, 0, 1)];
        let mut per_led = Aw3225Log::default();
        assert!(send_aw3225qf_direct(&mut per_led, &split).is_ok());
        assert_eq!(
            per_led.reports,
            vec![
                *aw3225qf_color_report(LED_LOGO, split[0]).as_bytes(),
                *aw3225qf_color_report(LED_NUMBER, split[1]).as_bytes(),
                *aw3225qf_color_report(LED_POWER, split[2]).as_bytes(),
            ]
        );

        let same = [Rgb8::new(4, 5, 6); 3];
        let mut collapsed = Aw3225Log::default();
        assert!(send_aw3225qf_zone(&mut collapsed, 2, &same).is_ok());
        assert_eq!(
            collapsed.reports,
            vec![*aw3225qf_color_report(LED_ALL, same[0]).as_bytes()]
        );

        let mut monitor = Aw3423Log::default();
        assert!(send_aw3423_direct(&mut monitor, &same).is_ok());
        assert_eq!(monitor.writes.len(), 3);
        assert!(matches!(
            &monitor.writes[2],
            Aw3423Write::Long(LongKind::Color, color)
                if color[69] == LED_ALL && color[74] == 0xFC && color[70..73] == [4, 5, 6]
        ));
        let mut zoned = Aw3423Log {
            fault: Aw3423Fault::Color,
            ..Aw3423Log::default()
        };
        let error = send_aw3423_zone(&mut zoned, 1, &split);
        assert!(matches!(
            error,
            Err(DirectSendError::Transport(Aw3423Error::Transport {
                step: Aw3423Step::Color,
                ..
            }))
        ));
        assert_eq!(zoned.writes.len(), 2);
    }

    #[test]
    fn aw3225qf_init_apply_writes_three_reports_and_short_write_stops() {
        let mut writer = Aw3225Log::default();
        assert!(send_aw3225qf_init(&mut writer).is_ok());
        assert_eq!(writer.reports.len(), 3);
        assert_eq!(writer.reports[0], *aw3225qf_init_reports()[0].as_bytes());

        let mut failing = Aw3225Log {
            short_at: Some(1),
            ..Aw3225Log::default()
        };
        let error = send_aw3225qf_init(&mut failing);
        assert!(matches!(
            error,
            Err(ExactWriteError::ShortWrite {
                expected: AW3225_REPORT_LEN,
                actual: 0,
            })
        ));
        assert_eq!(failing.reports.len(), 1);
    }

    #[test]
    fn aw3423_packets_login_key_and_companion_bytes_are_exact() {
        assert_eq!(
            aw3423_init_report().as_bytes(),
            &[0x00, 0x40, 0xE1, 0x01, 0x00]
        );
        assert_eq!(companion_byte(LED_LOGO), 0xF6);
        assert_eq!(companion_byte(LED_NUMBER), 0xF5);
        assert_eq!(companion_byte(LED_POWER), 0xFF);
        assert_eq!(companion_byte(LED_ALL), 0xFC);
        assert_eq!(companion_byte(0x00), 0xFC);
        assert_eq!(
            BASE_SYN_KEY,
            [0xCA, 0xFE, 0x7D, 0x7E, 0x48, 0x74, 0x33, 0xF4]
        );
        assert_eq!(generate_key(&[0; CHALLENGE_LEN]), BASE_SYN_KEY);

        let mut odd = odd_challenge();
        assert_eq!(
            generate_key(&odd),
            [0xCA, 0xEF, 0xF5, 0x4D, 0x0C, 0x21, 0x55, 0x83]
        );
        odd[16] = 0x00;
        assert_eq!(
            generate_key(&odd),
            [0xCA, 0xEF, 0xF5, 0x4D, 0x0C, 0x21, 0x55, 0x83]
        );
        let mut even = odd_challenge();
        even[15] = 0x00;
        assert_eq!(
            generate_key(&even),
            [0x42, 0x67, 0xD7, 0xC5, 0x84, 0xA9, 0x57, 0xF4]
        );

        let key = generate_key(&odd_challenge());
        let login = aw3423_login_report(key);
        let mut expected_login = [0u8; AW3423_REPORT_LEN];
        expected_login[1] = 0x40;
        expected_login[2] = 0xE1;
        expected_login[3] = 0x02;
        expected_login[65..73].copy_from_slice(&key);
        assert_eq!(login.as_bytes(), &expected_login);

        let color = aw3423_color_report(LED_LOGO, Rgb8::new(0x11, 0x22, 0x33));
        let mut expected_color = [0u8; AW3423_REPORT_LEN];
        expected_color[1] = 0x40;
        expected_color[2] = 0xC6;
        expected_color[7] = 0x0A;
        expected_color[9] = 0x6E;
        expected_color[11] = 0x82;
        expected_color[65] = 0x51;
        expected_color[66] = 0x87;
        expected_color[67] = 0xD0;
        expected_color[68] = 0x04;
        expected_color[69] = LED_LOGO;
        expected_color[70] = 0x11;
        expected_color[71] = 0x22;
        expected_color[72] = 0x33;
        expected_color[73] = 0x64;
        expected_color[74] = 0xF6;
        assert_eq!(color.as_bytes(), &expected_color);
        assert_eq!(
            aw3423_color_report(LED_ALL, Rgb8::BLACK).as_bytes()[74],
            0xFC
        );
        assert_eq!(AW3423DWF_COLOR_DELAY, Duration::from_millis(200));
        assert_eq!(AW3423_REPORT_LEN, 193);
        assert_eq!(CHALLENGE_LEN, 17);
    }

    #[test]
    fn challenge_slice_drops_report_id_and_keeps_seventeen_bytes() {
        let mut report = [0u8; AW3423_REPORT_LEN];
        report[0] = 0xFF;
        report[1] = 0x10;
        report[17] = 0x20;
        report[18] = 0x30;
        let payload = challenge_from_input_report(&report);
        assert_eq!(payload[0], 0x10);
        assert_eq!(payload[16], 0x20);
        assert_eq!(payload.len(), 17);
    }

    #[test]
    fn aw3423_send_color_logs_in_then_colors_and_ignores_read_errors() {
        let mut io = Aw3423Log::default();
        io.challenge[1..=CHALLENGE_LEN].copy_from_slice(&odd_challenge());
        assert!(send_aw3423_color(&mut io, LED_NUMBER, Rgb8::new(9, 8, 7)).is_ok());
        assert_eq!(io.writes.len(), 3);
        assert!(
            matches!(io.writes[0], Aw3423Write::Init(bytes) if bytes == [0x00, 0x40, 0xE1, 0x01, 0x00])
        );
        let expected_key = generate_key(&odd_challenge());
        assert!(matches!(
            &io.writes[1],
            Aw3423Write::Long(LongKind::Login, login) if login[65..73] == expected_key
        ));
        assert!(matches!(
            &io.writes[2],
            Aw3423Write::Long(LongKind::Color, color)
                if color[69] == LED_NUMBER && color[74] == 0xF5 && color[70..73] == [9, 8, 7]
        ));

        let mut failed_read = Aw3423Log {
            fault: Aw3423Fault::Read,
            ..Aw3423Log::default()
        };
        assert!(send_aw3423_color(&mut failed_read, LED_LOGO, Rgb8::BLACK).is_ok());
        assert!(matches!(
            &failed_read.writes[1],
            Aw3423Write::Long(LongKind::Login, login) if login[65..73] == BASE_SYN_KEY
        ));

        let mut failed_init = Aw3423Log {
            fault: Aw3423Fault::Init,
            ..Aw3423Log::default()
        };
        let error = send_aw3423_color(&mut failed_init, LED_LOGO, Rgb8::BLACK);
        assert!(matches!(
            error,
            Err(Aw3423Error::Transport {
                step: Aw3423Step::Init,
                ..
            })
        ));
        assert!(failed_init.writes.is_empty());

        let mut failed_login = Aw3423Log {
            fault: Aw3423Fault::Login,
            ..Aw3423Log::default()
        };
        let error = send_aw3423_color(&mut failed_login, LED_LOGO, Rgb8::BLACK);
        assert!(matches!(
            error,
            Err(Aw3423Error::Transport {
                step: Aw3423Step::Login,
                ..
            })
        ));
        assert_eq!(failed_login.writes.len(), 1);
    }

    #[test]
    fn direct_send_rejects_a_short_color_list_before_writing() {
        let mut aw3225 = Aw3225Log::default();
        let error = send_aw3225qf_direct(&mut aw3225, &[Rgb8::BLACK]);
        assert!(matches!(
            error,
            Err(Aw3225DirectError::Colors(InvalidColorCount {
                expected: 3,
                actual: 1,
            }))
        ));
        assert_eq!(aw3225.reports.len(), 0);

        let mut aw3423 = Aw3423Log::default();
        let error = send_aw3423_direct(&mut aw3423, &[]);
        assert!(matches!(
            error,
            Err(DirectSendError::Colors(InvalidColorCount {
                expected: 3,
                actual: 0,
            }))
        ));
        assert!(aw3423.writes.is_empty());
    }
}
