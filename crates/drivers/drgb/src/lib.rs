#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const REPORT_LEN: usize = 65;
pub const V4_REPORT_LEN: usize = 1025;
pub const KEEPALIVE_AFTER: Duration = Duration::from_millis(500);
pub const KEEPALIVE_POLL: Duration = Duration::from_millis(300);
pub const V4_FIRST_LEDS: usize = 316;
pub const V4_NEXT_LEDS: usize = 340;
pub const V3_PACKET_LEDS: usize = 21;
pub const V2_PACKET_LEDS: usize = 20;
pub const MAX_V4_LEDS: usize = 8192;
pub const MAX_V3_LEDS: usize = 1800;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Model {
    pub vendor_id: u16,
    pub product_id: u16,
    pub channels: usize,
    pub leds_per_channel: usize,
    pub protocol_version: u8,
}

const fn model(
    vendor_id: u16,
    product_id: u16,
    channels: usize,
    leds_per_channel: usize,
    protocol_version: u8,
) -> Model {
    Model {
        vendor_id,
        product_id,
        channels,
        leds_per_channel,
        protocol_version,
    }
}

pub const MODELS: [Model; 33] = [
    model(0x2486, 0x3608, 8, 512, 4),
    model(0x2486, 0x3616, 16, 256, 4),
    model(0x2486, 0x3628, 32, 256, 4),
    model(0x2486, 0x3636, 36, 256, 4),
    model(0x2486, 0x3204, 4, 256, 4),
    model(0x2486, 0x3216, 16, 256, 4),
    model(0x2486, 0x3F08, 8, 256, 4),
    model(0x2486, 0x3F16, 8, 256, 4),
    model(0x2486, 0x3F28, 16, 256, 4),
    model(0x2486, 0x3208, 8, 512, 4),
    model(0x2486, 0x3215, 16, 256, 4),
    model(0x2486, 0x3217, 16, 256, 4),
    model(0x2486, 0x3228, 32, 256, 4),
    model(0x2486, 0x3229, 32, 256, 4),
    model(0x2486, 0x3232, 32, 256, 4),
    model(0x2023, 0x1209, 8, 256, 3),
    model(0x2023, 0x1221, 16, 256, 3),
    model(0x2023, 0x1226, 30, 256, 3),
    model(0x2023, 0x1408, 8, 132, 1),
    model(0x2023, 0x1407, 8, 132, 1),
    model(0x2023, 0x1416, 16, 132, 1),
    model(0x2023, 0x1410, 10, 132, 1),
    model(0x2023, 0x1412, 12, 60, 1),
    model(0x2023, 0x1208, 8, 256, 2),
    model(0x2023, 0x1220, 16, 256, 2),
    model(0x2023, 0x1210, 16, 256, 2),
    model(0x2023, 0x1211, 6, 256, 2),
    model(0x2023, 0x1215, 6, 256, 2),
    model(0x1368, 0x6077, 8, 256, 3),
    model(0x1368, 0x6078, 8, 256, 3),
    model(0x1368, 0x6079, 8, 132, 3),
    model(0x2023, 0x1614, 14, 132, 1),
    model(0x2486, 0x1616, 16, 256, 4),
];

#[must_use]
pub const fn matcher(model: Model) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: model.vendor_id,
        product_id: model.product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    MODELS
        .iter()
        .copied()
        .find(|m| m.vendor_id == endpoint.vendor_id && m.product_id == endpoint.product_id)
}

#[must_use]
pub fn channel_name(model: Model, channel: usize) -> String {
    if model.channels == 6 {
        match channel {
            0 => "Strimer ATX1".into(),
            1..=2 => format!("Channel C{channel}"),
            3 => "Strimer GPU1".into(),
            4..=5 => format!("Channel D{}", channel - 3),
            _ => String::new(),
        }
    } else if model.channels == 10 || model.channels == 12 {
        format!("Channel {}", channel + 1)
    } else if model.channels == 14 {
        match channel {
            0..=3 => format!("LCD {}", channel + 1),
            4..=5 => format!("LED {}", channel + 1),
            6..=13 => format!("ARGB {}", channel - 5),
            _ => String::new(),
        }
    } else if channel < 8 {
        format!("Channel A{}", channel + 1)
    } else if channel < 16 {
        format!("Channel B{}", channel - 7)
    } else if model.channels == 30 {
        if channel < 24 {
            format!("Channel C{}", channel - 15)
        } else if channel < 30 {
            format!("Channel D{}", channel - 23)
        } else {
            String::new()
        }
    } else if channel < 22 {
        format!("Channel C{}", channel - 15)
    } else if channel < 28 {
        format!("Channel D{}", channel - 21)
    } else if channel < 36 {
        format!("Channel E{}", channel - 27)
    } else {
        String::new()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    pub report_len: usize,
    pub reports: Vec<Vec<u8>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidFrame {
    ZoneCount {
        expected: usize,
        actual: usize,
    },
    ZoneTooLarge {
        zone: usize,
        actual: usize,
        max: usize,
    },
    ColorCount {
        expected: usize,
        actual: usize,
    },
    TooManyLeds {
        actual: usize,
        max: usize,
    },
}
impl fmt::Display for InvalidFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneCount { expected, actual } => {
                write!(f, "DRGB expects {expected} zones, got {actual}")
            }
            Self::ZoneTooLarge { zone, actual, max } => {
                write!(f, "DRGB zone {zone} has {actual} LEDs, maximum is {max}")
            }
            Self::ColorCount { expected, actual } => {
                write!(f, "DRGB expects {expected} colors, got {actual}")
            }
            Self::TooManyLeds { actual, max } => {
                write!(f, "DRGB frame has {actual} LEDs, maximum is {max}")
            }
        }
    }
}
impl std::error::Error for InvalidFrame {}

fn validate(model: Model, zone_counts: &[usize], colors: &[Rgb8]) -> Result<usize, InvalidFrame> {
    if zone_counts.len() != model.channels {
        return Err(InvalidFrame::ZoneCount {
            expected: model.channels,
            actual: zone_counts.len(),
        });
    }
    for (zone, &count) in zone_counts.iter().enumerate() {
        if count > model.leds_per_channel {
            return Err(InvalidFrame::ZoneTooLarge {
                zone,
                actual: count,
                max: model.leds_per_channel,
            });
        }
    }
    let total: usize = zone_counts.iter().sum();
    if colors.len() != total {
        return Err(InvalidFrame::ColorCount {
            expected: total,
            actual: colors.len(),
        });
    }
    Ok(total)
}

fn report65(data: &[u8; 64]) -> Vec<u8> {
    let mut out = vec![0u8; REPORT_LEN];
    out[1..].copy_from_slice(data);
    out
}

fn fs_color_reports(colors: &[Rgb8], array: u8) -> Vec<Vec<u8>> {
    let mut rgb = vec![0u8; colors.len() * 3];
    for (chunk, c) in rgb
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(colors.iter().copied())
    {
        chunk.copy_from_slice(&[c.r, c.g, c.b]);
    }
    let packets = colors.len().div_ceil(V3_PACKET_LEDS);
    let offset = if array == 0x64 { 100u16 } else { 92u16 };
    let mut reports = Vec::with_capacity(packets);
    for i in 0..packets {
        let mut out = vec![0u8; REPORT_LEN];
        let last = i + 1 == packets;
        let command = if last {
            u16::from(array) + offset + u16::try_from(i).unwrap_or(u16::MAX)
        } else {
            u16::from(array) + u16::try_from(i).unwrap_or(u16::MAX)
        };
        out[1] = u8::try_from(command & 0xFF).unwrap_or(0);
        let start = i * 63;
        let end = (start + 63).min(rgb.len());
        out[2..2 + end.saturating_sub(start)].copy_from_slice(&rgb[start..end]);
        reports.push(out);
    }
    reports
}

/// Builds the exact native whole-device Direct transaction for one DRGB model.
///
/// # Errors
/// Returns an error for invalid topology/color cardinality or a native frame-size limit.
#[allow(clippy::too_many_lines)]
pub fn frame(model: Model, zone_counts: &[usize], colors: &[Rgb8]) -> Result<Frame, InvalidFrame> {
    let total = validate(model, zone_counts, colors)?;
    match model.protocol_version {
        4 => {
            if total > MAX_V4_LEDS {
                return Err(InvalidFrame::TooManyLeds {
                    actual: total,
                    max: MAX_V4_LEDS,
                });
            }
            let packets = if total <= V4_FIRST_LEDS {
                1
            } else {
                1 + (total - V4_FIRST_LEDS).div_ceil(V4_NEXT_LEDS)
            };
            let mut payload = vec![0u8; packets * 1020];
            for (zone, &count) in zone_counts.iter().enumerate() {
                payload[zone * 2] = 0;
                payload[zone * 2 + 1] = u8::try_from(count & 0xFF).unwrap_or(0);
            }
            let mut offset = 72;
            for c in colors {
                payload[offset..offset + 3].copy_from_slice(&[c.r, c.g, c.b]);
                offset += 3;
            }
            let mut remaining = total;
            let mut reports = Vec::with_capacity(packets);
            for i in 0..packets {
                let mut out = vec![0u8; V4_REPORT_LEN];
                out[1] = u8::try_from(i + 100).unwrap_or(u8::MAX);
                out[2] = u8::try_from(packets + 99).unwrap_or(u8::MAX);
                if i == 0 {
                    out[3] = u8::from(remaining >= 256);
                    out[4] = if remaining >= V4_FIRST_LEDS {
                        60
                    } else {
                        u8::try_from(remaining & 0xFF).unwrap_or(0)
                    };
                    remaining = remaining.saturating_sub(V4_FIRST_LEDS);
                } else {
                    out[3] = u8::from(remaining >= 256);
                    out[4] = if remaining >= V4_NEXT_LEDS {
                        84
                    } else {
                        u8::try_from(remaining & 0xFF).unwrap_or(0)
                    };
                    remaining = remaining.saturating_sub(V4_NEXT_LEDS);
                }
                let start = i * 1020;
                out[5..].copy_from_slice(&payload[start..start + 1020]);
                reports.push(out);
            }
            Ok(Frame {
                report_len: V4_REPORT_LEN,
                reports,
            })
        }
        3 | 1 => {
            if total > MAX_V3_LEDS {
                return Err(InvalidFrame::TooManyLeds {
                    actual: total,
                    max: MAX_V3_LEDS,
                });
            }
            let mut config = [0u8; 64];
            config[0] = if model.protocol_version == 3 {
                0x60
            } else {
                0x46
            };
            config[1] = 0xBB;
            for (zone, &count) in zone_counts.iter().enumerate() {
                config[2 + zone * 2] = 0;
                config[3 + zone * 2] = u8::try_from(count & 0xFF).unwrap_or(0);
            }
            let array = if model.protocol_version == 3 {
                0x64
            } else {
                0x47
            };
            let mut reports = vec![report65(&config)];
            reports.extend(fs_color_reports(colors, array));
            Ok(Frame {
                report_len: REPORT_LEN,
                reports,
            })
        }
        2 => {
            let mut reports = Vec::new();
            let mut base = 0usize;
            for (zone, &count) in zone_counts.iter().enumerate() {
                let native_count = u8::try_from(count & 0xFF).unwrap_or(0);
                let packet_count = usize::from(native_count).div_ceil(V2_PACKET_LEDS);
                let zone_colors = &colors[base..base + count];
                let mut rgb = vec![0u8; usize::from(native_count) * 3];
                for (slot, c) in rgb
                    .as_chunks_mut::<3>()
                    .0
                    .iter_mut()
                    .zip(zone_colors.iter().copied())
                {
                    slot.copy_from_slice(&[c.r, c.g, c.b]);
                }
                for packet in 0..packet_count {
                    let mut data = [0u8; 64];
                    data[0] = u8::try_from(packet + 1).unwrap_or(u8::MAX);
                    data[1] = u8::try_from(packet_count).unwrap_or(u8::MAX);
                    data[2] = u8::try_from(zone).unwrap_or(u8::MAX);
                    data[3] = 0xBB;
                    let start = packet * 60;
                    let end = (start + 60).min(rgb.len());
                    data[4..4 + end.saturating_sub(start)].copy_from_slice(&rgb[start..end]);
                    reports.push(report65(&data));
                }
                base += count;
            }
            Ok(Frame {
                report_len: REPORT_LEN,
                reports,
            })
        }
        _ => unreachable!("pinned DRGB table only contains protocol versions 1-4"),
    }
}

#[must_use]
pub fn keepalive_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[1] = 0x65;
    OutputReport::from_array(bytes)
}

#[derive(Debug)]
pub struct ApplyError<E>(pub E);
impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DRGB HID write failed: {}", self.0)
    }
}
impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

/// Writes a frame through the appropriately-sized HID output writer.
///
/// # Errors
/// Returns the first transport or short-write error.
pub fn apply65<W: OutputWriter<REPORT_LEN>>(
    io: &mut W,
    frame: &Frame,
) -> Result<(), openrustygb_driver_api::ExactWriteError<W::Error>> {
    debug_assert_eq!(frame.report_len, REPORT_LEN);
    for bytes in &frame.reports {
        let mut array = [0u8; REPORT_LEN];
        array.copy_from_slice(bytes);
        write_exact(io, &OutputReport::from_array(array))?;
    }
    Ok(())
}

/// Writes a v4 frame through a 1025-byte HID output writer.
///
/// # Errors
/// Returns the first transport or short-write error.
pub fn apply_v4<W: OutputWriter<V4_REPORT_LEN>>(
    io: &mut W,
    frame: &Frame,
) -> Result<(), openrustygb_driver_api::ExactWriteError<W::Error>> {
    debug_assert_eq!(frame.report_len, V4_REPORT_LEN);
    for bytes in &frame.reports {
        let mut array = [0u8; V4_REPORT_LEN];
        array.copy_from_slice(bytes);
        write_exact(io, &OutputReport::from_array(array))?;
    }
    Ok(())
}

#[must_use]
pub fn description(name: &str, model: Model) -> ControllerDescription {
    ControllerDescription {
        name: name.into(),
        vendor: "DRGB".into(),
        description: "DRGB Controller Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0xFFFF,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: (0..model.channels)
            .map(|i| channel_name(model, i))
            .collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_native_device_ids_are_unique_and_matchable() {
        assert_eq!(MODELS.len(), 33);
        for (i, m) in MODELS.iter().enumerate() {
            assert!(
                !MODELS[..i]
                    .iter()
                    .any(|p| p.vendor_id == m.vendor_id && p.product_id == m.product_id)
            );
            let endpoint = HidEndpointInfo::new(
                std::sync::Arc::<[u8]>::from(&b"x"[..]),
                m.vendor_id,
                m.product_id,
                9,
                0xABCD,
                0x1234,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&endpoint), Some(*m));
            assert!(matcher(*m).matches(&endpoint));
        }
    }

    #[test]
    fn channel_names_preserve_native_special_layouts() {
        let six = MODELS.iter().copied().find(|m| m.channels == 6).unwrap();
        assert_eq!(channel_name(six, 0), "Strimer ATX1");
        assert_eq!(channel_name(six, 3), "Strimer GPU1");
        let thirty = MODELS.iter().copied().find(|m| m.channels == 30).unwrap();
        assert_eq!(channel_name(thirty, 16), "Channel C1");
        assert_eq!(channel_name(thirty, 24), "Channel D1");
        let fourteen = MODELS.iter().copied().find(|m| m.channels == 14).unwrap();
        assert_eq!(channel_name(fourteen, 0), "LCD 1");
        assert_eq!(channel_name(fourteen, 6), "ARGB 1");
    }

    #[test]
    fn v4_first_packet_preserves_header_and_zone_counts() {
        let m = MODELS[0];
        let mut counts = vec![0usize; m.channels];
        counts[0] = 2;
        let f = frame(m, &counts, &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(f.report_len, 1025);
        assert_eq!(f.reports.len(), 1);
        let r = &f.reports[0];
        assert_eq!(&r[..7], &[0, 100, 100, 0, 2, 0, 2]);
        assert_eq!(&r[77..83], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn v3_configuration_and_last_packet_command_are_exact() {
        let m = MODELS[15];
        let mut counts = vec![0usize; m.channels];
        counts[0] = 1;
        let f = frame(m, &counts, &[Rgb8::new(7, 8, 9)]).unwrap();
        assert_eq!(&f.reports[0][1..5], &[0x60, 0xBB, 0, 1]);
        assert_eq!(f.reports[1][1], 0xC8);
        assert_eq!(&f.reports[1][2..5], &[7, 8, 9]);
    }

    #[test]
    fn v1_and_v2_wire_shapes_match_native() {
        let v1 = MODELS[18];
        let mut counts = vec![0usize; v1.channels];
        counts[0] = 1;
        let f = frame(v1, &counts, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(&f.reports[0][1..5], &[0x46, 0xBB, 0, 1]);
        assert_eq!(f.reports[1][1], 0xA3);

        let v2 = MODELS[23];
        let mut counts = vec![0usize; v2.channels];
        counts[0] = 1;
        let f = frame(v2, &counts, &[Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(&f.reports[0][1..8], &[1, 1, 0, 0xBB, 4, 5, 6]);
    }

    #[test]
    fn keepalive_is_deterministic_safe_version_of_native_uninitialized_tail() {
        let r = keepalive_report();
        assert_eq!(r.as_bytes()[1], 0x65);
        assert!(r.as_bytes()[2..].iter().all(|b| *b == 0));
        assert_eq!(KEEPALIVE_AFTER, Duration::from_millis(500));
        assert_eq!(KEEPALIVE_POLL, Duration::from_millis(300));
    }

    #[test]
    fn invalid_topology_is_rejected_before_transport() {
        let m = MODELS[0];
        assert!(matches!(
            frame(m, &[], &[]),
            Err(InvalidFrame::ZoneCount { .. })
        ));
        let mut counts = vec![0usize; m.channels];
        counts[0] = m.leds_per_channel + 1;
        assert!(matches!(
            frame(m, &counts, &[]),
            Err(InvalidFrame::ZoneTooLarge { .. })
        ));
    }

    #[test]
    fn native_zone_count_u8_narrowing_is_preserved() {
        let v4 = MODELS[0];
        let mut counts = vec![0usize; v4.channels];
        counts[0] = 256;
        let f = frame(v4, &counts, &vec![Rgb8::BLACK; 256]).unwrap();
        assert_eq!(&f.reports[0][5..7], &[0, 0]);

        let v3 = MODELS[15];
        let mut counts = vec![0usize; v3.channels];
        counts[0] = 256;
        let f = frame(v3, &counts, &vec![Rgb8::BLACK; 256]).unwrap();
        assert_eq!(&f.reports[0][3..5], &[0, 0]);
    }
}
