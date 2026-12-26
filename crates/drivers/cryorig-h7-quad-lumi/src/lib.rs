#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
    write_exact,
};

pub const REPORT_LEN: usize = 65;
pub const FIRMWARE_RESPONSE_LEN: usize = 17;
pub const LEDS_PER_ZONE: usize = 5;
pub const ZONE_COUNT: usize = 2;

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x1E71,
    product_id: 0x1712,
    interface_number: None,
    usage_page: None,
    usage: None,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum CryorigMode {
    Direct = 0x00,
    Fading = 0x01,
    RainbowWave = 0x02,
    Marquee = 0x03,
    CoverMarquee = 0x04,
    Alternating = 0x05,
    Breathing = 0x06,
    Pulsing = 0x07,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Right,
    Left,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Zone(usize),
    Speed(u8),
    Direction(CryorigMode),
    ColorCount {
        mode: CryorigMode,
        count: usize,
        min: usize,
        max: usize,
    },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zone(zone) => write!(f, "CRYORIG zone must be 0 or 1, got {zone}"),
            Self::Speed(speed) => write!(f, "CRYORIG speed must be in 0..=4, got {speed}"),
            Self::Direction(mode) => write!(f, "CRYORIG {mode:?} does not expose direction"),
            Self::ColorCount {
                mode,
                count,
                min,
                max,
            } => write!(
                f,
                "CRYORIG {mode:?} requires {min}..={max} colors, got {count}"
            ),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Debug)]
pub enum FirmwareQueryError<E> {
    Output(ExactWriteError<E>),
    Input(E),
}

impl<E: fmt::Display> fmt::Display for FirmwareQueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Output(error) => write!(f, "could not send CRYORIG firmware request: {error}"),
            Self::Input(error) => write!(f, "could not read CRYORIG firmware response: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for FirmwareQueryError<E> {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FirmwareQuery(OutputReport<REPORT_LEN>);

impl FirmwareQuery {
    #[must_use]
    pub const fn new() -> Self {
        let mut bytes = [0; REPORT_LEN];
        bytes[0] = 0x02;
        bytes[1] = 0x5C;
        Self(OutputReport::from_array(bytes))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }

    /// Sends the native firmware request and reads the 17-byte reply.
    ///
    /// # Errors
    ///
    /// Returns a transport or short-write error. Like the native implementation,
    /// short input reads are retried until a complete 17-byte response arrives.
    pub fn apply<IO, E>(&self, io: &mut IO) -> Result<String, FirmwareQueryError<E>>
    where
        IO: OutputWriter<REPORT_LEN, Error = E> + InputReader<FIRMWARE_RESPONSE_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        write_exact(io, &self.0).map_err(FirmwareQueryError::Output)?;
        let mut response = [0; FIRMWARE_RESPONSE_LEN];
        loop {
            let read = io
                .read_input(&mut response)
                .map_err(FirmwareQueryError::Input)?;
            if read == FIRMWARE_RESPONSE_LEN {
                break;
            }
        }
        Ok(format!("{}.{}", response[0x0D], response[0x0E]))
    }
}

impl Default for FirmwareQuery {
    fn default() -> Self {
        Self::new()
    }
}

fn packet(
    zone: usize,
    mode: CryorigMode,
    direction: Direction,
    color_index: u8,
    speed: u8,
    colors: &[Rgb8],
) -> Result<OutputReport<REPORT_LEN>, InvalidSettings> {
    if zone >= ZONE_COUNT {
        return Err(InvalidSettings::Zone(zone));
    }
    if speed > 4 {
        return Err(InvalidSettings::Speed(speed));
    }

    let mut bytes = [0; REPORT_LEN];
    bytes[0] = 0x02;
    bytes[1] = 0x4C;
    bytes[2] = u8::try_from(zone + 1).expect("two zones fit in u8")
        | if direction == Direction::Left {
            0x10
        } else {
            0
        };
    bytes[3] = mode as u8;
    bytes[4] = (color_index << 5) | speed;
    let start = 5 + zone * 15;
    for (index, color) in colors.iter().enumerate() {
        let offset = start + index * 3;
        bytes[offset..offset + 3].copy_from_slice(&[color.g, color.r, color.b]);
    }
    Ok(OutputReport::from_array(bytes))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectTransaction(OutputReport<REPORT_LEN>);

impl DirectTransaction {
    /// Serializes one native five-LED fixed-color zone report.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid zone or color count.
    pub fn new(zone: usize, colors: &[Rgb8]) -> Result<Self, InvalidSettings> {
        if colors.len() != LEDS_PER_ZONE {
            return Err(InvalidSettings::ColorCount {
                mode: CryorigMode::Direct,
                count: colors.len(),
                min: LEDS_PER_ZONE,
                max: LEDS_PER_ZONE,
            });
        }
        Ok(Self(packet(
            zone,
            CryorigMode::Direct,
            Direction::Right,
            0,
            0,
            colors,
        )?))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }

    /// Sends one exact native direct-color report.
    ///
    /// # Errors
    ///
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectTransaction {
    reports: Vec<OutputReport<REPORT_LEN>>,
}

impl EffectTransaction {
    /// Serializes the native mode transaction for one zone.
    ///
    /// # Errors
    ///
    /// Returns an error when the zone, speed, or mode-specific color count is invalid.
    pub fn new(
        zone: usize,
        mode: CryorigMode,
        speed: u8,
        direction: Direction,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if mode == CryorigMode::Direct {
            return Ok(Self {
                reports: vec![DirectTransaction::new(zone, colors)?.0],
            });
        }
        let (min, max) = match mode {
            CryorigMode::RainbowWave => (0, 0),
            CryorigMode::Marquee => (1, 1),
            CryorigMode::Alternating => (1, 2),
            CryorigMode::Fading
            | CryorigMode::CoverMarquee
            | CryorigMode::Breathing
            | CryorigMode::Pulsing => (1, 8),
            CryorigMode::Direct => unreachable!(),
        };
        if !(min..=max).contains(&colors.len()) {
            return Err(InvalidSettings::ColorCount {
                mode,
                count: colors.len(),
                min,
                max,
            });
        }
        if zone >= ZONE_COUNT {
            return Err(InvalidSettings::Zone(zone));
        }
        if speed > 4 {
            return Err(InvalidSettings::Speed(speed));
        }
        let directional = matches!(
            mode,
            CryorigMode::RainbowWave
                | CryorigMode::Marquee
                | CryorigMode::CoverMarquee
                | CryorigMode::Alternating
        );
        if direction == Direction::Left && !directional {
            return Err(InvalidSettings::Direction(mode));
        }

        if colors.is_empty() {
            return Ok(Self {
                reports: vec![packet(zone, mode, direction, 0, speed, &[])?],
            });
        }

        let mut reports = Vec::with_capacity(colors.len());
        for (index, color) in colors.iter().copied().enumerate() {
            let repeated = [color; LEDS_PER_ZONE];
            let color_index = u8::try_from(index).map_err(|_| InvalidSettings::ColorCount {
                mode,
                count: colors.len(),
                min,
                max,
            })?;
            reports.push(packet(
                zone,
                mode,
                direction,
                color_index,
                speed,
                &repeated,
            )?);
        }
        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<REPORT_LEN>] {
        &self.reports
    }

    /// Sends all reports in native order.
    ///
    /// # Errors
    ///
    /// Stops on the first transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.reports {
            write_exact(writer, report)?;
        }
        Ok(())
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn mode_description(name: &str, mode: CryorigMode, color_mode: ModeColorMode) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: mode as u32,
        color_mode,
        speed: (mode != CryorigMode::Direct).then_some(SpeedRange {
            min: 0,
            max: 4,
            current: 2,
        }),
        brightness: None,
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    let mut led_names = Vec::with_capacity(ZONE_COUNT * LEDS_PER_ZONE);
    for zone in ["Logo", "Underglow"] {
        for index in 1..=LEDS_PER_ZONE {
            led_names.push(format!("{zone}, LED {index}"));
        }
    }
    ControllerDescription {
        name: "CRYORIG H7 Quad Lumi".into(),
        vendor: "CRYORIG".into(),
        description: "CRYORIG H7 Quad Lumi Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            mode_description("Direct", CryorigMode::Direct, ModeColorMode::PerLed),
            mode_description("Fading", CryorigMode::Fading, ModeColorMode::ModeSpecific),
            mode_description(
                "Rainbow Wave",
                CryorigMode::RainbowWave,
                ModeColorMode::None,
            ),
            mode_description("Marquee", CryorigMode::Marquee, ModeColorMode::ModeSpecific),
            mode_description(
                "Cover Marquee",
                CryorigMode::CoverMarquee,
                ModeColorMode::ModeSpecific,
            ),
            mode_description(
                "Alternating",
                CryorigMode::Alternating,
                ModeColorMode::ModeSpecific,
            ),
            mode_description("Pulsing", CryorigMode::Pulsing, ModeColorMode::ModeSpecific),
            mode_description(
                "Breathing",
                CryorigMode::Breathing,
                ModeColorMode::ModeSpecific,
            ),
        ],
        zone_names: vec!["Logo".into(), "Underglow".into()],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Default)]
    struct FakeIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: VecDeque<(usize, [u8; FIRMWARE_RESPONSE_LEN])>,
        write_len: Option<usize>,
    }

    impl OutputWriter<REPORT_LEN> for FakeIo {
        type Error = Infallible;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(self.write_len.unwrap_or(REPORT_LEN))
        }
    }

    impl InputReader<FIRMWARE_RESPONSE_LEN> for FakeIo {
        type Error = Infallible;
        fn read_input(
            &mut self,
            report: &mut [u8; FIRMWARE_RESPONSE_LEN],
        ) -> Result<usize, Self::Error> {
            let (read, response) = self.reads.pop_front().expect("test response");
            *report = response;
            Ok(read)
        }
    }

    fn endpoint(vid: u16, pid: u16, interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"cryorig-test"[..]),
            vid,
            pid,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_preserves_native_vid_pid_only_contract() {
        assert!(matches(&endpoint(0x1E71, 0x1712, 0, 0xFF00, 1)));
        assert!(matches(&endpoint(0x1E71, 0x1712, 7, 1, 2)));
        assert!(!matches(&endpoint(0x1E71, 0x1713, 0, 0xFF00, 1)));
        assert!(!matches(&endpoint(0x1E70, 0x1712, 0, 0xFF00, 1)));
    }

    #[test]
    fn firmware_exchange_is_zero_padded_and_parses_native_offsets() {
        let mut response = [0; FIRMWARE_RESPONSE_LEN];
        response[0x0D] = 3;
        response[0x0E] = 14;
        let mut io = FakeIo {
            reads: VecDeque::from([(FIRMWARE_RESPONSE_LEN, response)]),
            ..FakeIo::default()
        };
        assert_eq!(FirmwareQuery::new().apply(&mut io).unwrap(), "3.14");
        assert_eq!(&io.writes[0][..2], &[0x02, 0x5C]);
        assert!(io.writes[0][2..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn firmware_exchange_retries_short_read_like_native() {
        let mut response = [0; FIRMWARE_RESPONSE_LEN];
        response[0x0D] = 1;
        response[0x0E] = 9;
        let mut io = FakeIo {
            reads: VecDeque::from([(16, [0; FIRMWARE_RESPONSE_LEN]), (17, response)]),
            ..FakeIo::default()
        };
        assert_eq!(FirmwareQuery::new().apply(&mut io).unwrap(), "1.9");
    }

    #[test]
    fn direct_reports_preserve_zone_offsets_and_grb_wire_order() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
        ];
        let logo = DirectTransaction::new(0, &colors).unwrap();
        assert_eq!(&logo.report().as_bytes()[..8], &[2, 0x4C, 1, 0, 0, 2, 1, 3]);
        let underglow = DirectTransaction::new(1, &colors).unwrap();
        assert_eq!(&underglow.report().as_bytes()[..5], &[2, 0x4C, 2, 0, 0]);
        assert_eq!(&underglow.report().as_bytes()[20..23], &[2, 1, 3]);
    }

    #[test]
    fn direct_transaction_rejects_short_transport_write() {
        let colors = [Rgb8::BLACK; LEDS_PER_ZONE];
        let mut io = FakeIo {
            write_len: Some(REPORT_LEN - 1),
            ..FakeIo::default()
        };
        assert!(matches!(
            DirectTransaction::new(0, &colors).unwrap().apply(&mut io),
            Err(ExactWriteError::ShortWrite {
                expected: REPORT_LEN,
                actual
            }) if actual == REPORT_LEN - 1
        ));
    }

    #[test]
    fn effect_packets_preserve_color_index_direction_speed_and_repetition() {
        let tx = EffectTransaction::new(
            1,
            CryorigMode::Alternating,
            4,
            Direction::Left,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(tx.reports().len(), 2);
        assert_eq!(&tx.reports()[0].as_bytes()[..5], &[2, 0x4C, 0x12, 5, 4]);
        assert_eq!(&tx.reports()[0].as_bytes()[20..26], &[2, 1, 3, 2, 1, 3]);
        assert_eq!(tx.reports()[1].as_bytes()[4], 0x24);
    }

    #[test]
    fn rainbow_is_colorless_and_settings_ranges_are_enforced() {
        let rainbow =
            EffectTransaction::new(0, CryorigMode::RainbowWave, 2, Direction::Right, &[]).unwrap();
        assert_eq!(rainbow.reports().len(), 1);
        assert_eq!(&rainbow.reports()[0].as_bytes()[..5], &[2, 0x4C, 1, 2, 2]);
        assert!(EffectTransaction::new(0, CryorigMode::Marquee, 2, Direction::Right, &[]).is_err());
        assert!(
            EffectTransaction::new(2, CryorigMode::RainbowWave, 2, Direction::Right, &[]).is_err()
        );
        assert!(
            EffectTransaction::new(0, CryorigMode::RainbowWave, 5, Direction::Right, &[]).is_err()
        );
    }

    #[test]
    fn controller_shape_matches_native_zones_leds_and_mode_order() {
        let device = description();
        assert_eq!(device.device_type, DeviceType::Cooler);
        assert_eq!(device.zone_names, ["Logo", "Underglow"]);
        assert_eq!(device.led_names.len(), 10);
        assert_eq!(device.led_names[0], "Logo, LED 1");
        assert_eq!(device.led_names[9], "Underglow, LED 5");
        assert_eq!(
            device
                .modes
                .iter()
                .map(|mode| mode.value)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 7, 6]
        );
    }
}
