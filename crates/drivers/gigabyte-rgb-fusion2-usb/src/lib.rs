//! Gigabyte RGB Fusion 2 USB motherboard HID (ITE IT8297 / IT5702 / IT5711 / GC-USB).
//!
//! Direct updates are 64-byte HID feature reports (`hid_send_feature_report`).
//! This crate does not open HID devices.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const IT8297_VID: u16 = 0x048D;
pub const GC_USB_VID: u16 = 0x0414;
pub const PID_8297: u16 = 0x8297;
pub const PID_8950: u16 = 0x8950;
pub const PID_5702: u16 = 0x5702;
pub const PID_5711: u16 = 0x5711;
pub const PID_GC_USB: u16 = 0xA100;
pub const USAGE_PAGE: u16 = 0xFF89;
pub const USAGE: u16 = 0xCC;
pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0xCC;
pub const DETECTOR_NAME: &str = "Gigabyte RGB Fusion 2 USB";
pub const LEDS_PER_PACKET: usize = 19;

pub const EFFECT_STATIC: u8 = 1;
pub const HDR_D_LED1: u8 = 5;
pub const HDR_D_LED2: u8 = 6;
pub const HDR_D_LED3: u8 = 7;
pub const HDR_D_LED4: u8 = 8;
pub const LED4: u8 = 3;
pub const HDR_D_LED1_ARGB: u8 = 0x58;
pub const HDR_D_LED2_ARGB: u8 = 0x59;
pub const HDR_D_LED3_ARGB: u8 = 0x62;
pub const HDR_D_LED4_ARGB: u8 = 0x63;

const APPLY_CMD: u8 = 0x28;
const STRIP_BUILTIN_CMD: u8 = 0x32;

const fn pu_match(vendor_id: u16, product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id,
        product_id,
        interface_number: None,
        usage_page: Some(USAGE_PAGE),
        usage: Some(USAGE),
    }
}

/// Native `REGISTER_HID_DETECTOR_PU` for ITE `048D:8297`.
pub const MATCH_8297: HidDeviceMatch = pu_match(IT8297_VID, PID_8297);
/// Native `REGISTER_HID_DETECTOR_PU` for ITE `048D:8950`.
pub const MATCH_8950: HidDeviceMatch = pu_match(IT8297_VID, PID_8950);
/// Native `REGISTER_HID_DETECTOR_PU` for ITE `048D:5702`.
pub const MATCH_5702: HidDeviceMatch = pu_match(IT8297_VID, PID_5702);
/// Native `REGISTER_HID_DETECTOR_PU` for ITE `048D:5711`.
pub const MATCH_5711: HidDeviceMatch = pu_match(IT8297_VID, PID_5711);
/// Native `REGISTER_HID_DETECTOR_PU` for GC-USB `0414:A100`.
pub const MATCH_GC_USB: HidDeviceMatch = pu_match(GC_USB_VID, PID_GC_USB);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
}

/// Native `REGISTER_HID_DETECTOR_PU` lines in source order.
pub const DETECTORS: [Detector; 5] = [
    Detector {
        name: DETECTOR_NAME,
        matcher: MATCH_8297,
    },
    Detector {
        name: DETECTOR_NAME,
        matcher: MATCH_8950,
    },
    Detector {
        name: DETECTOR_NAME,
        matcher: MATCH_5702,
    },
    Detector {
        name: DETECTOR_NAME,
        matcher: MATCH_5711,
    },
    Detector {
        name: DETECTOR_NAME,
        matcher: MATCH_GC_USB,
    },
];

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<HidDeviceMatch> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher.matches(endpoint))
        .map(|detector| detector.matcher)
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Gigabyte RGB Fusion 2 USB Direct requires {} color(s), got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCount {}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(ColorCount),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Transport(error) => {
                write!(
                    formatter,
                    "Gigabyte RGB Fusion 2 USB HID feature write failed: {error}"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Native `GigabyteCalibrationsLookup` encoding (`raw[0] | raw[1]<<8 | raw[2]<<16`).
#[must_use]
pub fn encode_calibration(order: &str) -> u32 {
    match order.to_ascii_uppercase().as_str() {
        "BGR" => 0x00_02_01_00,
        "BRG" => 0x00_02_00_01,
        "GRB" => 0x00_01_00_02,
        "GBR" => 0x00_01_02_00,
        "RGB" => 0x00_00_01_02,
        "RBG" => 0x00_00_02_01,
        _ => 0,
    }
}

#[must_use]
fn rgb_to_bgr_color(color: Rgb8) -> u32 {
    u32::from(color.b) | (u32::from(color.g) << 8) | (u32::from(color.r) << 16)
}

/// Native `PktRGB::Init` header remap onto ARGB registers.
#[must_use]
pub const fn argb_header(hdr: u8) -> u8 {
    match hdr {
        LED4 | HDR_D_LED2 => HDR_D_LED2_ARGB,
        HDR_D_LED3 => HDR_D_LED3_ARGB,
        HDR_D_LED4 => HDR_D_LED4_ARGB,
        _ => HDR_D_LED1_ARGB,
    }
}

/// Native `PktEffect::Init` zone mask and header for `led`.
#[must_use]
pub fn effect_zone(led: i32, product_id: u16) -> (u8, u32) {
    let led = if product_id == PID_GC_USB { -1 } else { led };
    if led == -1 {
        let zone0 = if product_id == PID_5711 { 0x07FF } else { 0xFF };
        (0x20, zone0)
    } else if led < 8 {
        (0x20 + u8::try_from(led).unwrap_or(0), 1u32 << led)
    } else if led < 11 {
        (0x90 + u8::try_from(led - 8).unwrap_or(0), 1u32 << led)
    } else {
        (0, 0)
    }
}

/// Native `SetLEDEffect` Static packet used by Direct motherboard LEDs.
#[must_use]
pub fn static_effect_report(led: i32, product_id: u16, color: Rgb8) -> OutputReport<REPORT_LEN> {
    let (header, zone0) = effect_zone(led, product_id);
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1] = header;
    bytes[2..6].copy_from_slice(&zone0.to_le_bytes());
    bytes[11] = EFFECT_STATIC;
    bytes[12] = 0xFF;
    bytes[14..18].copy_from_slice(&rgb_to_bgr_color(color).to_le_bytes());
    OutputReport::from_array(bytes)
}

/// Native `ApplyEffect` packet (`PktEffectApply`, not the 5711 fast-apply path).
#[must_use]
pub fn apply_effect_report(zone_mask: u32) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1] = APPLY_CMD;
    bytes[2..6].copy_from_slice(&zone_mask.to_le_bytes());
    OutputReport::from_array(bytes)
}

/// Native `SetStripBuiltinEffectState` `CC 32` packet.
#[must_use]
pub fn strip_builtin_report(hdr: i32, enable: bool, product_id: u16) -> OutputReport<REPORT_LEN> {
    let bitmask = if hdr == -1 {
        match product_id {
            PID_GC_USB => 0x01,
            PID_5711 => 0x01 | 0x02 | 0x08 | 0x10,
            _ => 0x01 | 0x02,
        }
    } else {
        match u8::try_from(hdr).unwrap_or(0) {
            LED4 | HDR_D_LED2 | HDR_D_LED2_ARGB => 0x02,
            HDR_D_LED3 | HDR_D_LED3_ARGB => 0x08,
            HDR_D_LED4 | HDR_D_LED4_ARGB => 0x10,
            _ => 0x01,
        }
    };
    let disabled = if enable { 0 } else { bitmask };
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1] = STRIP_BUILTIN_CMD;
    bytes[2] = disabled;
    OutputReport::from_array(bytes)
}

/// Native `SetStripColors` packets (19 LEDs per report, calibration byte order).
#[must_use]
pub fn strip_color_reports(
    hdr: u8,
    colors: &[Rgb8],
    byteorder: u32,
) -> Vec<OutputReport<REPORT_LEN>> {
    let header = argb_header(hdr);
    let bo_r = ((byteorder >> 16) & 0xFF) as usize;
    let bo_g = ((byteorder >> 8) & 0xFF) as usize;
    let bo_b = (byteorder & 0xFF) as usize;
    let mut reports = Vec::new();
    let mut sent = 0_u16;
    let mut index = 0_usize;
    while index < colors.len() {
        let remaining = colors.len() - index;
        let count = remaining.min(LEDS_PER_PACKET);
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[0] = REPORT_ID;
        bytes[1] = header;
        let bcount = u8::try_from(count * 3).unwrap_or(0);
        bytes[2..4].copy_from_slice(&sent.to_le_bytes());
        bytes[4] = bcount;
        for (slot, color) in colors[index..index + count].iter().enumerate() {
            let offset = (slot * 3) + 5;
            bytes[offset + bo_r] = color.r;
            bytes[offset + bo_g] = color.g;
            bytes[offset + bo_b] = color.b;
        }
        sent = sent.saturating_add(u16::from(bcount));
        index += count;
        reports.push(OutputReport::from_array(bytes));
    }
    reports
}

/// Device-wide Direct: Static `SetLEDEffect(-1)` then `ApplyEffect`.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write unless `colors` is one LED.
pub fn apply_direct<W: FeatureWriter<REPORT_LEN>>(
    writer: &mut W,
    product_id: u16,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(ColorCount {
            expected: 1,
            actual: colors.len(),
        }));
    };
    let effect = static_effect_report(-1, product_id, *color);
    let (_, zone0) = effect_zone(-1, product_id);
    send_feature(writer, &effect).map_err(Error::Transport)?;
    send_feature(writer, &apply_effect_report(zone0)).map_err(Error::Transport)?;
    Ok(())
}

/// Direct ARGB strip: disable builtin effects, send `PktRGB` chunks, apply.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is empty.
pub fn apply_strip_direct<W: FeatureWriter<REPORT_LEN>>(
    writer: &mut W,
    product_id: u16,
    hdr: u8,
    colors: &[Rgb8],
    byteorder: u32,
) -> Result<(), Error<W::Error>> {
    if colors.is_empty() {
        return Err(Error::ColorCount(ColorCount {
            expected: 1,
            actual: 0,
        }));
    }
    send_feature(
        writer,
        &strip_builtin_report(i32::from(hdr), false, product_id),
    )
    .map_err(Error::Transport)?;
    for report in strip_color_reports(hdr, colors, byteorder) {
        send_feature(writer, &report).map_err(Error::Transport)?;
    }
    send_feature(writer, &apply_effect_report(0)).map_err(Error::Transport)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Default)]
    struct Capture {
        reports: Vec<[u8; REPORT_LEN]>,
    }

    impl FeatureWriter<REPORT_LEN> for Capture {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    struct Closed;

    impl FeatureWriter<REPORT_LEN> for Closed {
        type Error = std::io::Error;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    fn endpoint(vendor_id: u16, product_id: u16, usage_page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"fusion2-usb-test"[..]),
            vendor_id,
            product_id,
            0,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_positives_follow_native_register_lines() {
        for detector in DETECTORS {
            let info = endpoint(
                detector.matcher.vendor_id,
                detector.matcher.product_id,
                USAGE_PAGE,
                USAGE,
            );
            assert_eq!(match_model(&info), Some(detector.matcher));
        }
        assert_eq!(DETECTORS.len(), 5);
    }

    #[test]
    fn matcher_rejects_wrong_vid_pid_and_usage() {
        assert!(match_model(&endpoint(IT8297_VID, PID_8297, 0xFF00, USAGE)).is_none());
        assert!(match_model(&endpoint(IT8297_VID, PID_8297, USAGE_PAGE, 0x01)).is_none());
        assert!(match_model(&endpoint(IT8297_VID, 0x1234, USAGE_PAGE, USAGE)).is_none());
        assert!(match_model(&endpoint(0x1234, PID_8297, USAGE_PAGE, USAGE)).is_none());
        assert!(match_model(&endpoint(GC_USB_VID, PID_8297, USAGE_PAGE, USAGE)).is_none());
    }

    #[test]
    fn static_effect_packet_is_direct_static_with_bgr_color0() {
        let color = Rgb8 {
            r: 0x11,
            g: 0x22,
            b: 0x33,
        };
        let bytes = static_effect_report(-1, PID_8297, color);
        let packet = bytes.as_bytes();
        assert_eq!(packet[0], REPORT_ID);
        assert_eq!(packet[1], 0x20);
        assert_eq!(&packet[2..6], &0xFFu32.to_le_bytes());
        assert_eq!(packet[11], EFFECT_STATIC);
        assert_eq!(packet[12], 0xFF);
        assert_eq!(packet[13], 0);
        assert_eq!(&packet[14..18], &[0x33, 0x22, 0x11, 0]);
        assert_eq!(&packet[22..30], &[0; 8]);
    }

    #[test]
    fn static_effect_zone_follows_pid_init() {
        let color = Rgb8 { r: 1, g: 0, b: 0 };
        let it5711 = static_effect_report(-1, PID_5711, color);
        assert_eq!(&it5711.as_bytes()[2..6], &0x07FFu32.to_le_bytes());
        let gc = static_effect_report(3, PID_GC_USB, color);
        assert_eq!(gc.as_bytes()[1], 0x20);
        assert_eq!(&gc.as_bytes()[2..6], &0xFFu32.to_le_bytes());
        let led2 = static_effect_report(2, PID_8297, color);
        assert_eq!(led2.as_bytes()[1], 0x22);
        assert_eq!(&led2.as_bytes()[2..6], &4u32.to_le_bytes());
        let led9 = static_effect_report(9, PID_5711, color);
        assert_eq!(led9.as_bytes()[1], 0x91);
        assert_eq!(&led9.as_bytes()[2..6], &(1u32 << 9).to_le_bytes());
    }

    #[test]
    fn apply_packet_is_cc_28_with_zone_mask() {
        let packet = apply_effect_report(0xFF);
        assert_eq!(packet.as_bytes()[0], REPORT_ID);
        assert_eq!(packet.as_bytes()[1], APPLY_CMD);
        assert_eq!(&packet.as_bytes()[2..6], &0xFFu32.to_le_bytes());
        assert_eq!(&packet.as_bytes()[6..], &[0; 58]);
    }

    #[test]
    fn strip_header_remaps_to_argb_registers() {
        assert_eq!(argb_header(HDR_D_LED1), HDR_D_LED1_ARGB);
        assert_eq!(argb_header(LED4), HDR_D_LED2_ARGB);
        assert_eq!(argb_header(HDR_D_LED2), HDR_D_LED2_ARGB);
        assert_eq!(argb_header(HDR_D_LED3), HDR_D_LED3_ARGB);
        assert_eq!(argb_header(HDR_D_LED4), HDR_D_LED4_ARGB);
        assert_eq!(argb_header(0), HDR_D_LED1_ARGB);
    }

    #[test]
    fn strip_rgb_calibration_writes_rgb_at_native_offsets() {
        let color = Rgb8 {
            r: 0xAA,
            g: 0xBB,
            b: 0xCC,
        };
        let reports = strip_color_reports(HDR_D_LED1, &[color], encode_calibration("RGB"));
        assert_eq!(reports.len(), 1);
        let packet = reports[0].as_bytes();
        assert_eq!(packet[0], REPORT_ID);
        assert_eq!(packet[1], HDR_D_LED1_ARGB);
        assert_eq!(&packet[2..4], &0u16.to_le_bytes());
        assert_eq!(packet[4], 3);
        assert_eq!(&packet[5..8], &[0xAA, 0xBB, 0xCC]);
        let bgr = strip_color_reports(HDR_D_LED2, &[color], encode_calibration("BGR"));
        assert_eq!(bgr[0].as_bytes()[1], HDR_D_LED2_ARGB);
        assert_eq!(&bgr[0].as_bytes()[5..8], &[0xCC, 0xBB, 0xAA]);
    }

    #[test]
    fn strip_chunks_nineteen_leds_per_packet() {
        let colors = vec![Rgb8 { r: 1, g: 2, b: 3 }; 20];
        let reports = strip_color_reports(HDR_D_LED1, &colors, encode_calibration("RGB"));
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].as_bytes()[4], 19 * 3);
        assert_eq!(&reports[0].as_bytes()[2..4], &0u16.to_le_bytes());
        assert_eq!(reports[1].as_bytes()[4], 3);
        assert_eq!(&reports[1].as_bytes()[2..4], &(19u16 * 3).to_le_bytes());
        assert_eq!(&reports[1].as_bytes()[5..8], &[1, 2, 3]);
    }

    #[test]
    fn apply_direct_sends_static_then_apply_and_rejects_wrong_count() {
        let color = Rgb8 {
            r: 0x10,
            g: 0x20,
            b: 0x30,
        };
        let mut io = Capture::default();
        apply_direct(&mut io, PID_8297, &[color]).unwrap();
        assert_eq!(io.reports.len(), 2);
        assert_eq!(
            io.reports[0],
            *static_effect_report(-1, PID_8297, color).as_bytes()
        );
        assert_eq!(io.reports[1], *apply_effect_report(0xFF).as_bytes());

        let err = apply_direct(&mut Closed, PID_8297, &[]).unwrap_err();
        assert!(matches!(
            err,
            Error::ColorCount(ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        let two = [color, Rgb8 { r: 0, g: 0, b: 0 }];
        assert!(apply_direct(&mut Closed, PID_8297, &two).is_err());
    }

    #[test]
    fn apply_strip_direct_disables_builtin_then_writes_rgb_chunks() {
        let colors = [Rgb8 { r: 9, g: 8, b: 7 }];
        let mut io = Capture::default();
        apply_strip_direct(
            &mut io,
            PID_8297,
            HDR_D_LED1,
            &colors,
            encode_calibration("RGB"),
        )
        .unwrap();
        assert_eq!(
            io.reports[0],
            *strip_builtin_report(5, false, PID_8297).as_bytes()
        );
        assert_eq!(io.reports[0][1], STRIP_BUILTIN_CMD);
        assert_eq!(io.reports[0][2], 0x01);
        assert_eq!(
            io.reports[1],
            *strip_color_reports(HDR_D_LED1, &colors, encode_calibration("RGB"))[0].as_bytes()
        );
        assert_eq!(
            io.reports.last().copied(),
            Some(*apply_effect_report(0).as_bytes())
        );
        assert!(apply_strip_direct(&mut Closed, PID_8297, HDR_D_LED1, &[], 0).is_err());
    }

    #[test]
    fn encode_calibration_matches_native_lookup() {
        assert_eq!(encode_calibration("RGB"), 0x0000_0102);
        assert_eq!(encode_calibration("BGR"), 0x0002_0100);
        assert_eq!(encode_calibration("off"), 0);
    }
}
