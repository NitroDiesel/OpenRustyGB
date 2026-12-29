//! Klipsch `ProMedia` Lumina speakers.
//!
//! Vendor interface 4 carries `A5 5A 70 <cmd> <length> 00 <data> <checksum>`
//! frames in 257-byte reports. State comes back through an input control
//! transfer. Direct mode also needs `LampArrayControl` on interface 5, except on
//! Windows, where the OS owns that interface.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{Duration, Instant};

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

/// Report ID byte plus the 256-byte report.
pub const REPORT_LEN: usize = 257;
pub const LAMP_ARRAY_CONTROL_LEN: usize = 2;
pub const LEDS_PER_SATELLITE: usize = 6;
pub const LED_COUNT: usize = 12;
pub const BRIGHTNESS_MAX: u8 = 100;

/// Covers the 12 seconds the speakers take to answer after power-up.
pub const STATE_TIMEOUT: Duration = Duration::from_secs(15);
pub const STATE_DELAY: Duration = Duration::from_millis(100);
pub const MODE_DELAY: Duration = Duration::from_millis(300);
pub const LAMP_ARRAY_DELAY: Duration = Duration::from_millis(200);
/// Frames closer than about 5 ms are dropped and the LEDs fall back to white.
pub const FRAME_INTERVAL: Duration = Duration::from_millis(50);

/// Each satellite's 2 x 3 layout. The bottom row is wired left, right, center.
pub const SATELLITE_MATRIX: [[u8; 3]; 2] = [[0, 1, 2], [3, 5, 4]];

const VENDOR_ID: u16 = 0x18B5;
const PRODUCT_ID: u16 = 0x0070;
const HEADER: [u8; 3] = [0xA5, 0x5A, 0x70];
const FRAME_OVERHEAD: usize = 7;
const PRESET_BASE: u32 = 0x100;

const CMD_LIGHT_MODE: u8 = 0x0B;
const CMD_LED_LEVEL: u8 = 0x0F;
const CMD_CUSTOM_LIGHTING: u8 = 0x11;
const CMD_CUSTOM_RGB: u8 = 0x1A;
const LED_LEVEL_SELECTOR: u8 = 1;

const MODE_RAINBOW: u8 = 0x01;
const MODE_BREATHE: u8 = 0x02;
const MODE_STATIC: u8 = 0x03;
const MODE_AURORA: u8 = 0x04;
const MODE_MUSIC_REACT: u8 = 0x05;
const MODE_OFF: u8 = 0x06;
/// "Screen React" in Klipsch's app.
const MODE_DIRECT: u8 = 0x07;
/// Native sentinel for a state that was not read.
const MODE_UNKNOWN: u8 = 0xFF;

const STATE_LIGHT_MODE: usize = 13;
const STATE_SERIAL: std::ops::Range<usize> = 14..29;
const STATE_FIRMWARE: std::ops::Range<usize> = 35..40;
const STATE_LED_LEVEL: usize = 50;
const STATE_CUSTOM_RGB: usize = 54;
const STATE_MIN_LEN: usize = STATE_CUSTOM_RGB + 6;

pub const VENDOR_MATCH: HidDeviceMatch = interface(4);
pub const LAMP_ARRAY_MATCH: HidDeviceMatch = interface(5);

const fn interface(number: i32) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: PRODUCT_ID,
        interface_number: Some(number),
        usage_page: None,
        usage: None,
    }
}

/// Upstream registers an empty detector for every interface of this product so
/// the generic HID `LampArray` detector skips it.
#[must_use]
pub const fn excludes_generic_lamp_array(vendor_id: u16, product_id: u16) -> bool {
    vendor_id == VENDOR_ID && product_id == PRODUCT_ID
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    VENDOR_MATCH.matches(endpoint)
}

/// Firmware color pair. Aurora and Music React only render these pairs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    light_mode: u8,
    primary: Rgb8,
    secondary: Rgb8,
}

const fn preset(name: &'static str, light_mode: u8, primary: Rgb8, secondary: Rgb8) -> Preset {
    Preset {
        name,
        light_mode,
        primary,
        secondary,
    }
}

const RED: Rgb8 = Rgb8::new(0xFF, 0, 0);
const ORANGE: Rgb8 = Rgb8::new(0xFF, 0x7F, 0);
const YELLOW: Rgb8 = Rgb8::new(0xFF, 0xFF, 0);
const CYAN: Rgb8 = Rgb8::new(0, 0xFF, 0xFF);
const BLUE: Rgb8 = Rgb8::new(0, 0, 0xFF);
const PURPLE: Rgb8 = Rgb8::new(0xFF, 0, 0xFF);
const PINK: Rgb8 = Rgb8::new(0xFF, 0, 0x7F);

pub static PRESETS: [Preset; 7] = [
    preset("Aurora Cool", MODE_AURORA, BLUE, CYAN),
    preset("Aurora Warm", MODE_AURORA, RED, ORANGE),
    // All zero colors select the default rotation.
    preset("Music React", MODE_MUSIC_REACT, Rgb8::BLACK, Rgb8::BLACK),
    preset("Music React Blue Purple", MODE_MUSIC_REACT, BLUE, PURPLE),
    preset("Music React Cyan Blue", MODE_MUSIC_REACT, CYAN, BLUE),
    preset("Music React Red Pink", MODE_MUSIC_REACT, RED, PINK),
    preset(
        "Music React Yellow Orange",
        MODE_MUSIC_REACT,
        YELLOW,
        ORANGE,
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lighting {
    Direct([Rgb8; LED_COUNT]),
    Static(Rgb8),
    Breathing(Rgb8),
    Rainbow,
    Preset(&'static Preset),
    Off,
}

impl Lighting {
    const fn light_mode(&self) -> u8 {
        match self {
            Self::Direct(_) => MODE_DIRECT,
            Self::Static(_) => MODE_STATIC,
            Self::Breathing(_) => MODE_BREATHE,
            Self::Rainbow => MODE_RAINBOW,
            Self::Preset(preset) => preset.light_mode,
            Self::Off => MODE_OFF,
        }
    }
}

/// Speaker state returned by the vendor interface.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    pub light_mode: u8,
    pub brightness: u8,
    pub primary: Rgb8,
    pub secondary: Rgb8,
    pub serial: String,
    pub firmware: String,
}

impl State {
    /// Parses a state report, or returns `None` until the speakers send a valid one.
    #[must_use]
    pub fn parse(report: &[u8]) -> Option<Self> {
        if report.len() < STATE_MIN_LEN
            || report[1..4] != HEADER
            || report[STATE_LIGHT_MODE] == MODE_UNKNOWN
        {
            return None;
        }
        let color =
            |offset: usize| Rgb8::new(report[offset], report[offset + 1], report[offset + 2]);
        Some(Self {
            light_mode: report[STATE_LIGHT_MODE],
            brightness: report[STATE_LED_LEVEL],
            primary: color(STATE_CUSTOM_RGB),
            secondary: color(STATE_CUSTOM_RGB + 3),
            serial: text(&report[STATE_SERIAL]),
            firmware: text(&report[STATE_FIRMWARE]),
        })
    }

    /// Index into [`description`]'s modes. The preset with the stored colors
    /// wins, then the first mode with the same firmware mode, then Direct.
    #[must_use]
    pub fn active_mode(&self) -> usize {
        let fixed = [MODE_DIRECT, MODE_STATIC, MODE_BREATHE, MODE_RAINBOW];
        if let Some(index) = fixed.iter().position(|mode| *mode == self.light_mode) {
            return index;
        }
        if self.light_mode == MODE_OFF {
            return fixed.len() + PRESETS.len();
        }
        let same_mode = |preset: &Preset| preset.light_mode == self.light_mode;
        PRESETS
            .iter()
            .position(|preset| {
                same_mode(preset)
                    && preset.primary == self.primary
                    && preset.secondary == self.secondary
            })
            .or_else(|| PRESETS.iter().position(same_mode))
            .map_or(0, |index| fixed.len() + index)
    }
}

fn text(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// The bare header that asks the speakers for a state report.
#[must_use]
pub fn state_request() -> [u8; REPORT_LEN] {
    let mut bytes = [0; REPORT_LEN];
    bytes[1..4].copy_from_slice(&HEADER);
    bytes
}

fn command<const DATA: usize>(command: u8, data: [u8; DATA]) -> [u8; REPORT_LEN] {
    let frame_len = DATA + FRAME_OVERHEAD;
    let mut bytes = state_request();
    bytes[4] = command;
    bytes[5] = u8::try_from(frame_len).expect("Lumina frame length fits in u8");
    bytes[7..7 + DATA].copy_from_slice(&data);
    let sum = bytes[1..frame_len]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    bytes[frame_len] = sum.wrapping_neg();
    bytes
}

fn led_frame(colors: &[Rgb8; LED_COUNT]) -> [u8; REPORT_LEN] {
    let mut data = [0; LED_COUNT * 3];
    for (target, color) in data.as_chunks_mut::<3>().0.iter_mut().zip(colors) {
        target.copy_from_slice(&[color.r, color.g, color.b]);
    }
    command(CMD_CUSTOM_LIGHTING, data)
}

/// Both speaker interfaces. An interrupt or feature read must not stand in for
/// [`LuminaIo::get_input_report`].
pub trait LuminaIo {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Writes one output report to vendor interface 4.
    ///
    /// # Errors
    ///
    /// Returns the transport error.
    fn write_report(&mut self, report: &[u8; REPORT_LEN]) -> Result<usize, Self::Error>;

    /// Reads one report from vendor interface 4 with an input control transfer.
    ///
    /// # Errors
    ///
    /// Returns the transport error.
    fn get_input_report(&mut self, report: &mut [u8; REPORT_LEN]) -> Result<usize, Self::Error>;

    /// Sends `LampArrayControl` to interface 5. Returns `false` when that
    /// interface is not available and nothing was sent.
    ///
    /// # Errors
    ///
    /// Returns the transport error.
    fn send_lamp_array_control(
        &mut self,
        report: &[u8; LAMP_ARRAY_CONTROL_LEN],
    ) -> Result<bool, Self::Error>;
}

pub trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&mut self, duration: Duration);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

#[derive(Debug)]
pub enum LuminaError<E> {
    Transport(E),
    ShortWrite {
        actual: usize,
    },
    InvalidBrightness(u8),
    /// No valid state arrived in time, with the last transport error if any.
    NoState(Option<E>),
}

impl<E: fmt::Display> fmt::Display for LuminaError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Klipsch Lumina HID I/O failed: {error}"),
            Self::ShortWrite { actual } => write!(
                f,
                "short Klipsch Lumina write: expected {REPORT_LEN} bytes, wrote {actual}"
            ),
            Self::InvalidBrightness(value) => write!(
                f,
                "Klipsch Lumina brightness must be 0 to {BRIGHTNESS_MAX}, got {value}"
            ),
            Self::NoState(None) => f.write_str("Klipsch Lumina returned no valid state report"),
            Self::NoState(Some(error)) => write!(
                f,
                "Klipsch Lumina returned no valid state report; last HID error: {error}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for LuminaError<E> {}

/// Speakers that answered a state request.
#[derive(Debug)]
pub struct Lumina<IO, C> {
    io: IO,
    clock: C,
    state: State,
    direct_unlocked: bool,
    last_frame: Instant,
}

impl<IO: LuminaIo, C: Clock> Lumina<IO, C> {
    /// Requests the speaker state. This writes a state request, so an
    /// enumeration-only probe must not call it.
    ///
    /// # Errors
    ///
    /// Returns [`LuminaError::NoState`] when no valid state arrives in 15 seconds.
    pub fn connect(mut io: IO, mut clock: C) -> Result<Self, LuminaError<IO::Error>> {
        let last_frame = clock.now();
        let state = read_state(&mut io, &mut clock)?;
        Ok(Self {
            io,
            clock,
            state,
            direct_unlocked: false,
            last_frame,
        })
    }

    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    /// Applies one mode in native order: mode, colors, then brightness. `None`
    /// keeps the stored brightness. Off never changes brightness.
    ///
    /// # Errors
    ///
    /// Returns [`LuminaError`]. Invalid brightness is rejected before any I/O.
    /// A failure after the mode change leaves that change in place.
    pub fn apply(
        &mut self,
        lighting: &Lighting,
        brightness: Option<u8>,
    ) -> Result<(), LuminaError<IO::Error>> {
        if let Some(value) = brightness.filter(|value| *value > BRIGHTNESS_MAX) {
            return Err(LuminaError::InvalidBrightness(value));
        }
        self.set_light_mode(lighting.light_mode())?;
        match lighting {
            Lighting::Direct(colors) => self.set_led_colors(colors)?,
            Lighting::Static(color) | Lighting::Breathing(color) => {
                self.set_custom_colors(*color, *color)?;
            }
            Lighting::Preset(preset) => self.set_custom_colors(preset.primary, preset.secondary)?,
            Lighting::Rainbow => {}
            Lighting::Off => return Ok(()),
        }
        match brightness {
            Some(level) if level != self.state.brightness => {
                self.send(&command(CMD_LED_LEVEL, [LED_LEVEL_SELECTOR, level]))?;
                self.state.brightness = level;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Sends one Direct frame, spaced from the last one by [`FRAME_INTERVAL`].
    /// The speakers must already be in Direct mode.
    ///
    /// # Errors
    ///
    /// Returns [`LuminaError`] when the frame is not fully accepted.
    pub fn set_led_colors(
        &mut self,
        colors: &[Rgb8; LED_COUNT],
    ) -> Result<(), LuminaError<IO::Error>> {
        let elapsed = self.clock.now().saturating_duration_since(self.last_frame);
        if let Some(wait) = FRAME_INTERVAL
            .checked_sub(elapsed)
            .filter(|wait| !wait.is_zero())
        {
            self.clock.sleep(wait);
        }
        self.send(&led_frame(colors))?;
        self.last_frame = self.clock.now();
        Ok(())
    }

    fn set_light_mode(&mut self, mode: u8) -> Result<(), LuminaError<IO::Error>> {
        // The speakers or Klipsch's app can change the mode at any time.
        self.state = read_state(&mut self.io, &mut self.clock)?;
        let changed = mode != self.state.light_mode;
        if changed {
            self.send(&command(CMD_LIGHT_MODE, [mode]))?;
            // A mode change clears the stored colors.
            self.state.light_mode = mode;
            self.state.primary = Rgb8::BLACK;
            self.state.secondary = Rgb8::BLACK;
            self.clock.sleep(MODE_DELAY);
        }
        if mode == MODE_DIRECT
            && (changed || !self.direct_unlocked)
            && self
                .io
                .send_lamp_array_control(&[6, 1])
                .map_err(LuminaError::Transport)?
        {
            self.clock.sleep(LAMP_ARRAY_DELAY);
            self.direct_unlocked = true;
        }
        Ok(())
    }

    /// The firmware redraws at full brightness when it receives colors, so
    /// unchanged colors are not sent.
    fn set_custom_colors(
        &mut self,
        primary: Rgb8,
        secondary: Rgb8,
    ) -> Result<(), LuminaError<IO::Error>> {
        if primary == self.state.primary && secondary == self.state.secondary {
            return Ok(());
        }
        self.send(&command(
            CMD_CUSTOM_RGB,
            [
                primary.r,
                primary.g,
                primary.b,
                secondary.r,
                secondary.g,
                secondary.b,
            ],
        ))?;
        self.state.primary = primary;
        self.state.secondary = secondary;
        Ok(())
    }

    fn send(&mut self, report: &[u8; REPORT_LEN]) -> Result<(), LuminaError<IO::Error>> {
        let actual = self
            .io
            .write_report(report)
            .map_err(LuminaError::Transport)?;
        if actual < REPORT_LEN {
            return Err(LuminaError::ShortWrite { actual });
        }
        Ok(())
    }
}

/// Repeats the request until a valid state arrives. Transport errors are
/// retried because the speakers ignore requests while powering up.
fn read_state<IO: LuminaIo, C: Clock>(
    io: &mut IO,
    clock: &mut C,
) -> Result<State, LuminaError<IO::Error>> {
    let start = clock.now();
    let mut last_error = None;
    while clock.now().saturating_duration_since(start) < STATE_TIMEOUT {
        if let Err(error) = io.write_report(&state_request()) {
            last_error = Some(error);
        }
        clock.sleep(STATE_DELAY);
        let mut report = [0; REPORT_LEN];
        match io.get_input_report(&mut report) {
            Ok(count) => {
                if let Some(state) = State::parse(&report[..count.min(REPORT_LEN)]) {
                    return Ok(state);
                }
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(LuminaError::NoState(last_error))
}

/// Describes the speakers using the brightness read from their state.
#[must_use]
pub fn description(brightness: u8) -> ControllerDescription {
    let mode = |name: &str, value: u32, color_mode| ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed: None,
        brightness: (value != u32::from(MODE_OFF)).then_some(BrightnessRange {
            min: 0,
            max: BRIGHTNESS_MAX,
            current: brightness,
        }),
    };
    let mut modes = vec![
        mode("Direct", MODE_DIRECT.into(), ModeColorMode::PerLed),
        mode("Static", MODE_STATIC.into(), ModeColorMode::ModeSpecific),
        mode(
            "Breathing",
            MODE_BREATHE.into(),
            ModeColorMode::ModeSpecific,
        ),
        mode("Rainbow", MODE_RAINBOW.into(), ModeColorMode::None),
    ];
    modes.extend(
        (PRESET_BASE..)
            .zip(&PRESETS)
            .map(|(value, preset)| mode(preset.name, value, ModeColorMode::None)),
    );
    modes.push(mode("Off", MODE_OFF.into(), ModeColorMode::None));

    let zones = ["Left Satellite", "Right Satellite"];
    let leds: [&str; LEDS_PER_SATELLITE] = [
        "Top Left",
        "Top Center",
        "Top Right",
        "Bottom Left",
        "Bottom Right",
        "Bottom Center",
    ];
    ControllerDescription {
        name: "Klipsch ProMedia Lumina".into(),
        vendor: "Klipsch".into(),
        description: "Klipsch ProMedia Lumina Device".into(),
        device_type: DeviceType::Speaker,
        modes,
        zone_names: zones.map(String::from).to_vec(),
        led_names: zones
            .iter()
            .flat_map(|zone| leds.iter().map(move |led| format!("{zone} {led}")))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug)]
    struct FakeClock {
        now: Instant,
        slept: Vec<Duration>,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                now: Instant::now(),
                slept: Vec::new(),
            }
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            self.now
        }

        fn sleep(&mut self, duration: Duration) {
            self.now += duration;
            self.slept.push(duration);
        }
    }

    /// Records commands and answers state requests like the speakers.
    #[derive(Debug)]
    struct Speakers {
        state: [u8; REPORT_LEN],
        commands: Vec<[u8; REPORT_LEN]>,
        requests: usize,
        ignore_requests: usize,
        lamp_array: bool,
        controls: Vec<[u8; 2]>,
        read_error: bool,
    }

    impl Speakers {
        fn new(light_mode: u8) -> Self {
            Self {
                state: state_report(light_mode, 80, [0; 6]),
                commands: Vec::new(),
                requests: 0,
                ignore_requests: 0,
                lamp_array: true,
                controls: Vec::new(),
                read_error: false,
            }
        }
    }

    impl LuminaIo for Speakers {
        type Error = io::Error;

        fn write_report(&mut self, report: &[u8; REPORT_LEN]) -> io::Result<usize> {
            if *report == state_request() {
                self.requests += 1;
            } else {
                self.commands.push(*report);
                if report[4] == CMD_LIGHT_MODE {
                    self.state = state_report(report[7], self.state[STATE_LED_LEVEL], [0; 6]);
                }
            }
            Ok(REPORT_LEN)
        }

        fn get_input_report(&mut self, report: &mut [u8; REPORT_LEN]) -> io::Result<usize> {
            if self.read_error {
                return Err(io::Error::other("stalled"));
            }
            if self.requests > self.ignore_requests {
                *report = self.state;
            }
            Ok(REPORT_LEN)
        }

        fn send_lamp_array_control(&mut self, report: &[u8; 2]) -> io::Result<bool> {
            if self.lamp_array {
                self.controls.push(*report);
            }
            Ok(self.lamp_array)
        }
    }

    fn state_report(light_mode: u8, brightness: u8, colors: [u8; 6]) -> [u8; REPORT_LEN] {
        let mut report = state_request();
        report[13] = light_mode;
        report[14..29].copy_from_slice(b"KL1234567890123");
        report[35..40].copy_from_slice(b"1.02\0");
        report[50] = brightness;
        report[54..60].copy_from_slice(&colors);
        report
    }

    fn connect(speakers: Speakers) -> Lumina<Speakers, FakeClock> {
        let mut lumina = Lumina::connect(speakers, FakeClock::new()).unwrap();
        lumina.clock.slept.clear();
        lumina
    }

    fn endpoint(product_id: u16, interface: i32) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"lumina"[..]),
            0x18B5,
            product_id,
            interface,
            0,
            0,
            None,
            None,
            None,
        )
    }

    fn command_ids(lumina: &Lumina<Speakers, FakeClock>) -> Vec<u8> {
        lumina.io.commands.iter().map(|bytes| bytes[4]).collect()
    }

    #[test]
    fn detector_uses_only_the_vendor_interface() {
        assert!(matches(&endpoint(0x0070, 4)));
        assert!(!matches(&endpoint(0x0070, 5)));
        assert!(!matches(&endpoint(0x0071, 4)));
        assert!(LAMP_ARRAY_MATCH.matches(&endpoint(0x0070, 5)));
        assert!(excludes_generic_lamp_array(0x18B5, 0x0070));
        assert!(!excludes_generic_lamp_array(0x18B5, 0x0071));
    }

    #[test]
    fn command_frames_are_byte_exact_and_sum_to_zero() {
        // A5+5A+70+0B+08+03 = 0x185, so the checksum is 0x7B.
        let mode = command(CMD_LIGHT_MODE, [3]);
        assert_eq!(&mode[..10], &[0, 0xA5, 0x5A, 0x70, 0x0B, 8, 0, 3, 0x7B, 0]);
        // A5+5A+70+0F+09+01+32 = 0x1BA, so the checksum is 0x46.
        let level = command(CMD_LED_LEVEL, [1, 50]);
        assert_eq!(
            &level[..11],
            &[0, 0xA5, 0x5A, 0x70, 0x0F, 9, 0, 1, 50, 0x46, 0]
        );
        let leds = led_frame(&[Rgb8::new(1, 2, 3); LED_COUNT]);
        assert_eq!(&leds[4..10], &[0x11, 43, 0, 1, 2, 3]);
        assert!(leds[44..].iter().all(|byte| *byte == 0));
        for frame in [mode, level, leds] {
            assert_eq!(
                frame.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
                0
            );
        }
    }

    #[test]
    fn state_parsing_uses_native_offsets_and_rejects_invalid_reports() {
        let report = state_report(2, 75, [1, 2, 3, 4, 5, 6]);
        assert_eq!(
            State::parse(&report).unwrap(),
            State {
                light_mode: 2,
                brightness: 75,
                primary: Rgb8::new(1, 2, 3),
                secondary: Rgb8::new(4, 5, 6),
                serial: "KL1234567890123".into(),
                firmware: "1.02".into(),
            }
        );
        assert!(State::parse(&report[..59]).is_none());
        assert!(State::parse(&[0; REPORT_LEN]).is_none());
        assert!(State::parse(&state_report(0xFF, 75, [0; 6])).is_none());
    }

    #[test]
    fn active_mode_prefers_the_preset_with_the_stored_colors() {
        let index = |mode, colors| {
            State::parse(&state_report(mode, 0, colors))
                .unwrap()
                .active_mode()
        };
        assert_eq!(index(7, [0; 6]), 0);
        assert_eq!(index(3, [9; 6]), 1);
        assert_eq!(index(2, [0; 6]), 2);
        assert_eq!(index(1, [0; 6]), 3);
        assert_eq!(index(4, [0xFF, 0, 0, 0xFF, 0x7F, 0]), 5);
        assert_eq!(index(4, [9; 6]), 4);
        assert_eq!(index(5, [0xFF, 0xFF, 0, 0xFF, 0x7F, 0]), 10);
        assert_eq!(index(6, [0; 6]), 11);
        assert_eq!(index(0x42, [0; 6]), 0);
    }

    #[test]
    fn connect_retries_until_the_speakers_answer() {
        let mut speakers = Speakers::new(3);
        speakers.ignore_requests = 4;
        let lumina = Lumina::connect(speakers, FakeClock::new()).unwrap();
        assert_eq!(lumina.io.requests, 5);
        assert_eq!(lumina.clock.slept, [STATE_DELAY; 5]);
        assert_eq!(lumina.state().brightness, 80);
        assert_eq!(lumina.io.commands.len(), 0);
    }

    #[test]
    fn missing_state_times_out_and_blocks_later_writes() {
        let mut speakers = Speakers::new(3);
        speakers.ignore_requests = usize::MAX;
        assert!(matches!(
            Lumina::connect(speakers, FakeClock::new()),
            Err(LuminaError::NoState(None))
        ));

        let mut lumina = connect(Speakers::new(3));
        lumina.io.read_error = true;
        lumina.io.requests = 0;
        assert!(matches!(
            lumina.apply(&Lighting::Rainbow, None),
            Err(LuminaError::NoState(Some(_)))
        ));
        assert_eq!(lumina.io.requests, 150);
        assert_eq!(lumina.io.commands.len(), 0);
    }

    #[test]
    fn static_sends_mode_colors_and_brightness_once() {
        let mut lumina = connect(Speakers::new(MODE_RAINBOW));
        let request = Lighting::Static(Rgb8::new(1, 2, 3));
        lumina.apply(&request, Some(50)).unwrap();
        assert_eq!(command_ids(&lumina), [0x0B, 0x1A, 0x0F]);
        assert_eq!(&lumina.io.commands[1][5..13], &[13, 0, 1, 2, 3, 1, 2, 3]);
        assert_eq!(lumina.clock.slept, [STATE_DELAY, MODE_DELAY]);
        assert_eq!(lumina.io.controls.len(), 0);

        lumina.io.state = state_report(MODE_STATIC, 50, [1, 2, 3, 1, 2, 3]);
        lumina.apply(&request, Some(50)).unwrap();
        assert_eq!(lumina.io.commands.len(), 3);
    }

    #[test]
    fn presets_and_off_send_only_what_changes() {
        let mut lumina = connect(Speakers::new(MODE_RAINBOW));
        // The default Music React colors are already zero after a mode change.
        lumina.apply(&Lighting::Preset(&PRESETS[2]), None).unwrap();
        assert_eq!(command_ids(&lumina), [0x0B]);
        lumina.apply(&Lighting::Preset(&PRESETS[3]), None).unwrap();
        assert_eq!(command_ids(&lumina), [0x0B, 0x1A]);
        lumina.apply(&Lighting::Off, Some(10)).unwrap();
        assert_eq!(command_ids(&lumina), [0x0B, 0x1A, 0x0B]);
        assert_eq!(lumina.io.commands[2][7], 6);
        assert_eq!(lumina.state().brightness, 80);
    }

    #[test]
    fn direct_unlocks_lamp_array_once_and_paces_frames() {
        let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
        let mut lumina = connect(Speakers::new(MODE_DIRECT));
        lumina.apply(&Lighting::Direct(colors), None).unwrap();
        lumina.apply(&Lighting::Direct(colors), None).unwrap();
        assert_eq!(command_ids(&lumina), [0x11, 0x11]);
        assert_eq!(lumina.io.controls, [[6, 1]]);
        assert_eq!(
            lumina.clock.slept,
            [STATE_DELAY, LAMP_ARRAY_DELAY, STATE_DELAY]
        );

        lumina.clock.slept.clear();
        lumina.clock.now += Duration::from_millis(20);
        lumina.set_led_colors(&colors).unwrap();
        assert_eq!(lumina.clock.slept, [Duration::from_millis(30)]);
    }

    #[test]
    fn direct_works_without_the_lamp_array_interface() {
        let mut speakers = Speakers::new(MODE_RAINBOW);
        speakers.lamp_array = false;
        let mut lumina = connect(speakers);
        lumina
            .apply(&Lighting::Direct([Rgb8::BLACK; LED_COUNT]), None)
            .unwrap();
        assert_eq!(command_ids(&lumina), [0x0B, 0x11]);
        assert_eq!(lumina.clock.slept, [STATE_DELAY, MODE_DELAY]);
    }

    #[test]
    fn invalid_brightness_is_rejected_before_io() {
        let mut lumina = connect(Speakers::new(MODE_RAINBOW));
        let requests = lumina.io.requests;
        assert!(matches!(
            lumina.apply(&Lighting::Rainbow, Some(101)),
            Err(LuminaError::InvalidBrightness(101))
        ));
        assert_eq!(lumina.io.requests, requests);
    }

    #[test]
    fn metadata_matches_native_modes_and_wiring() {
        let description = description(80);
        assert_eq!(description.modes.len(), 12);
        assert_eq!(description.modes[4].name, "Aurora Cool");
        assert_eq!(description.modes[4].value, 0x100);
        assert_eq!(description.modes[10].value, 0x106);
        assert_eq!(description.modes[0].brightness.unwrap().current, 80);
        assert!(description.modes[11].brightness.is_none());
        assert_eq!(description.led_names.len(), LED_COUNT);
        assert_eq!(description.led_names[4], "Left Satellite Bottom Right");
        assert_eq!(description.led_names[11], "Right Satellite Bottom Center");
        assert_eq!(SATELLITE_MATRIX, [[0, 1, 2], [3, 5, 4]]);
    }
}
