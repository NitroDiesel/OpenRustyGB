//! MM530 / `MM7xx` / MM711 / MM712 direct color reports.
//!
//! Brightness scaling is omitted: native direct modes ship brightness `0xFF`,
//! which leaves the color unchanged. MM712 always arms direct mode first
//! (`0x5A 0x81 0x02`) because this path has no cached mode.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::detect::{PID_MM530, PID_MM720, PID_MM730};
use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{REPORT_LEN, from_payload, write_reports};

const MM530_LEDS: usize = 3;
const MM7XX_LEDS: usize = 2;
const MM711_LEDS: usize = 2;
const MM712_LEDS: usize = 1;

fn put_rgb(bytes: &mut [u8; REPORT_LEN], index: usize, color: Rgb8) {
    bytes[index] = color.r;
    bytes[index + 1] = color.g;
    bytes[index + 2] = color.b;
}

fn zone_packet(buttons: Rgb8, logo: Rgb8, wheel: Rgb8, five_xx: bool) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x51;
    bytes[2] = 0xA8;
    if five_xx {
        put_rgb(&mut bytes, 5, buttons);
        put_rgb(&mut bytes, 11, wheel);
    } else {
        put_rgb(&mut bytes, 5, wheel);
        put_rgb(&mut bytes, 11, buttons);
    }
    put_rgb(&mut bytes, 8, logo);
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn mouse_led_count(product_id: u16) -> Option<usize> {
    match product_id {
        PID_MM530 => Some(MM530_LEDS),
        PID_MM720 | PID_MM730 => Some(MM7XX_LEDS),
        _ => None,
    }
}

/// # Errors
///
/// Returns [`ProtocolError::MouseProduct`] for MM531 and any other PID, or
/// [`ProtocolError::ColorCount`] for the wrong LED count.
pub fn mouse_reports(
    product_id: u16,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    let expected = mouse_led_count(product_id).ok_or(ProtocolError::MouseProduct(product_id))?;
    require_len(colors.len(), expected)?;
    let report = if product_id == PID_MM530 {
        zone_packet(colors[1], colors[2], colors[0], true)
    } else {
        zone_packet(Rgb8::BLACK, colors[1], colors[0], false)
    };
    Ok(vec![report])
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write for MM531, any other PID,
/// or the wrong LED count (3 for MM530, 2 for MM720/MM730).
pub fn apply_mouse<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    product_id: u16,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &mouse_reports(product_id, colors)?)
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not wheel and logo.
pub fn mouse_711_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), MM711_LEDS)?;
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x51;
    bytes[2] = 0xA8;
    put_rgb(&mut bytes, 5, colors[0]);
    put_rgb(&mut bytes, 8, colors[1]);
    Ok(vec![OutputReport::from_array(bytes)])
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not wheel + logo.
pub fn apply_mouse_711<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &mouse_711_reports(colors)?)
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not one LED.
pub fn mouse_712_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), MM712_LEDS)?;
    let color = colors[0];
    Ok(vec![
        from_payload(&[0x5A, 0x81, 0x02]),
        from_payload(&[0x5A, 0x81, 0x03, color.r, color.g, color.b]),
    ])
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not one LED.
pub fn apply_mouse_712<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &mouse_712_reports(colors)?)
}
