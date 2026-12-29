//! Corsair Void Pro headsets.
//!
//! Report `C8 01` hands lighting to the host and `C8 00` returns it to the
//! headset firmware. Report `CB <count>` carries register/value pairs. The mic
//! mute LED only works while the firmware owns the lighting.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{Duration, Instant};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter};

pub const LIGHTING_REPORT_LEN: usize = 3;
pub const REGISTER_REPORT_LEN: usize = 20;
/// A wireless headset that is switched off and on returns to firmware lighting,
/// so host control is requested again at this interval while colors are sent.
pub const HOST_REFRESH: Duration = Duration::from_secs(1);

const LIGHTING_REPORT_ID: u8 = 0xC8;
const REGISTER_REPORT_ID: u8 = 0xCB;
const REGISTER_PAIRS: u8 = 6;

pub const MATCHES: [HidDeviceMatch; 4] = [
    detector(0x0A14),
    detector(0x0A1A),
    detector(0x0A17),
    detector(0x0A1D),
];

const fn detector(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: 0x1B1C,
        product_id,
        interface_number: None,
        usage_page: Some(0xFFC5),
        usage: Some(0x01),
    }
}

#[must_use]
pub fn matcher(endpoint: &HidEndpointInfo) -> Option<HidDeviceMatch> {
    MATCHES
        .into_iter()
        .find(|candidate| candidate.matches(endpoint))
}

#[must_use]
pub const fn device_name(product_id: u16) -> Option<&'static str> {
    match product_id {
        0x0A14 | 0x0A1A => Some("Corsair Void Pro Wireless"),
        0x0A17 | 0x0A1D => Some("Corsair Void Pro USB"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightingOwner {
    Firmware,
    Host,
}

#[must_use]
pub const fn lighting_report(owner: LightingOwner) -> OutputReport<LIGHTING_REPORT_LEN> {
    let owner = match owner {
        LightingOwner::Firmware => 0,
        LightingOwner::Host => 1,
    };
    OutputReport::from_array([LIGHTING_REPORT_ID, owner, 0])
}

#[must_use]
pub fn color_report(left: Rgb8, right: Rgb8) -> OutputReport<REGISTER_REPORT_LEN> {
    let mut bytes = [0; REGISTER_REPORT_LEN];
    bytes[..14].copy_from_slice(&[
        REGISTER_REPORT_ID,
        REGISTER_PAIRS,
        0x1C,
        left.r,
        0x16,
        left.g,
        0x17,
        left.b,
        0x1D,
        right.r,
        0x18,
        right.g,
        0x19,
        right.b,
    ]);
    OutputReport::from_array(bytes)
}

/// A transport that can send both Void report sizes.
pub trait VoidOutput:
    OutputWriter<LIGHTING_REPORT_LEN, Error = <Self as VoidOutput>::IoError>
    + OutputWriter<REGISTER_REPORT_LEN, Error = <Self as VoidOutput>::IoError>
{
    type IoError: std::error::Error + Send + Sync + 'static;
}

impl<W, E> VoidOutput for W
where
    W: OutputWriter<LIGHTING_REPORT_LEN, Error = E> + OutputWriter<REGISTER_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    type IoError = E;
}

#[derive(Debug, Eq, PartialEq)]
pub enum VoidError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for VoidError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Corsair Void output failed: {error}"),
            Self::ShortWrite { expected, actual } => write!(
                f,
                "short Corsair Void write: expected {expected} bytes, wrote {actual}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for VoidError<E> {}

/// The Windows backend pads to the collection's largest report and returns that
/// padded length, so a count above `N` is a complete write.
fn write_report<const N: usize, W: OutputWriter<N>>(
    output: &mut W,
    report: &OutputReport<N>,
) -> Result<(), VoidError<W::Error>> {
    let actual = output.write_output(report).map_err(VoidError::Transport)?;
    if actual < N {
        return Err(VoidError::ShortWrite {
            expected: N,
            actual,
        });
    }
    Ok(())
}

/// Host lighting session. Creating it sends nothing; the first color update
/// takes control, and releasing or dropping it returns control to the firmware.
#[derive(Debug)]
pub struct HostLighting<'a, W: VoidOutput> {
    output: &'a mut W,
    last_request: Option<Instant>,
}

impl<'a, W: VoidOutput> HostLighting<'a, W> {
    #[must_use]
    pub const fn new(output: &'a mut W) -> Self {
        Self {
            output,
            last_request: None,
        }
    }

    /// Sends both earcup colors, requesting host control first when it is due.
    ///
    /// # Errors
    ///
    /// Returns [`VoidError`] when either report is not fully accepted.
    pub fn set_colors(
        &mut self,
        left: Rgb8,
        right: Rgb8,
        now: Instant,
    ) -> Result<(), VoidError<W::IoError>> {
        if self
            .last_request
            .is_none_or(|last| now.saturating_duration_since(last) >= HOST_REFRESH)
        {
            // Recorded before the write: a failed request may still have taken
            // control, so it must be released.
            self.last_request = Some(now);
            write_report(self.output, &lighting_report(LightingOwner::Host))?;
        }
        write_report(self.output, &color_report(left, right))
    }

    /// Returns lighting to the firmware. Does nothing if control was never requested.
    ///
    /// # Errors
    ///
    /// Returns [`VoidError`] when the report is not fully accepted.
    pub fn release(mut self) -> Result<(), VoidError<W::IoError>> {
        self.release_control()
    }

    fn release_control(&mut self) -> Result<(), VoidError<W::IoError>> {
        if self.last_request.take().is_none() {
            return Ok(());
        }
        write_report(self.output, &lighting_report(LightingOwner::Firmware))
    }
}

impl<W: VoidOutput> Drop for HostLighting<'_, W> {
    fn drop(&mut self) {
        // Best effort, like the native destructor. `release` reports failures.
        let _ = self.release_control();
    }
}

#[must_use]
pub fn description(product_id: u16) -> Option<ControllerDescription> {
    let earcups = || vec!["Left Earcup".into(), "Right Earcup".into()];
    Some(ControllerDescription {
        name: device_name(product_id)?.into(),
        vendor: "Corsair".into(),
        description: "Corsair Void Pro Headset Device".into(),
        device_type: DeviceType::Headset,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: earcups(),
        led_names: earcups(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    })
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    const LEFT: Rgb8 = Rgb8::new(1, 2, 3);
    const RIGHT: Rgb8 = Rgb8::new(4, 5, 6);
    const HOST: [u8; 3] = [0xC8, 1, 0];
    const FIRMWARE: [u8; 3] = [0xC8, 0, 0];

    #[derive(Debug, Default)]
    struct Recorder {
        writes: Vec<Vec<u8>>,
        fail_at: Option<usize>,
        returned: Option<usize>,
    }

    impl<const N: usize> OutputWriter<N> for Recorder {
        type Error = io::Error;

        fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
            let index = self.writes.len();
            self.writes.push(report.as_bytes().to_vec());
            if self.fail_at == Some(index) {
                return Err(io::Error::other("unplugged"));
            }
            Ok(self.returned.unwrap_or(N))
        }
    }

    fn endpoint(vendor_id: u16, product_id: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"void"[..]),
            vendor_id,
            product_id,
            3,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detectors_cover_all_four_products_on_the_lighting_collection() {
        for (product_id, name) in [
            (0x0A14, "Corsair Void Pro Wireless"),
            (0x0A1A, "Corsair Void Pro Wireless"),
            (0x0A17, "Corsair Void Pro USB"),
            (0x0A1D, "Corsair Void Pro USB"),
        ] {
            let matched = matcher(&endpoint(0x1B1C, product_id, 0xFFC5, 1)).unwrap();
            assert_eq!(matched.product_id, product_id);
            assert_eq!(description(product_id).unwrap().name, name);
        }
        for other in [
            endpoint(0x1B1D, 0x0A14, 0xFFC5, 1),
            endpoint(0x1B1C, 0x0A15, 0xFFC5, 1),
            endpoint(0x1B1C, 0x0A14, 0xFFC4, 1),
            endpoint(0x1B1C, 0x0A14, 0xFFC5, 2),
        ] {
            assert!(matcher(&other).is_none());
        }
        assert!(description(0x0A15).is_none());
    }

    #[test]
    fn color_report_matches_the_native_register_order() {
        assert_eq!(
            color_report(LEFT, RIGHT).as_bytes(),
            &[
                0xCB, 0x06, 0x1C, 1, 0x16, 2, 0x17, 3, 0x1D, 4, 0x18, 5, 0x19, 6, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn host_control_is_requested_first_refreshed_each_second_and_released() {
        let mut output = Recorder::default();
        let start = Instant::now();
        let color = color_report(LEFT, RIGHT).as_bytes().to_vec();
        let mut lighting = HostLighting::new(&mut output);
        for elapsed in [0, 999, 1000, 1500] {
            lighting
                .set_colors(LEFT, RIGHT, start + Duration::from_millis(elapsed))
                .unwrap();
        }
        lighting.release().unwrap();
        assert_eq!(
            output.writes,
            [
                HOST.to_vec(),
                color.clone(),
                color.clone(),
                HOST.to_vec(),
                color.clone(),
                color,
                FIRMWARE.to_vec(),
            ]
        );
    }

    #[test]
    fn an_unused_session_sends_nothing() {
        let mut output = Recorder::default();
        drop(HostLighting::new(&mut output));
        HostLighting::new(&mut output).release().unwrap();
        assert_eq!(output.writes.len(), 0);
    }

    #[test]
    fn a_failed_update_still_returns_control_to_the_firmware() {
        for fail_at in [0, 1] {
            let mut output = Recorder {
                fail_at: Some(fail_at),
                ..Recorder::default()
            };
            let mut lighting = HostLighting::new(&mut output);
            assert!(matches!(
                lighting.set_colors(LEFT, RIGHT, Instant::now()),
                Err(VoidError::Transport(_))
            ));
            drop(lighting);
            assert_eq!(output.writes.last().unwrap(), &FIRMWARE);
        }
    }

    #[test]
    fn padded_writes_pass_and_short_writes_fail() {
        for (returned, expected) in [(64, true), (2, false)] {
            let mut output = Recorder {
                returned: Some(returned),
                ..Recorder::default()
            };
            let result = HostLighting::new(&mut output).set_colors(LEFT, RIGHT, Instant::now());
            assert_eq!(result.is_ok(), expected);
        }
    }

    #[test]
    fn metadata_matches_native_zones() {
        let description = description(0x0A17).unwrap();
        assert_eq!(description.zone_names, ["Left Earcup", "Right Earcup"]);
        assert_eq!(description.led_names, description.zone_names);
        assert_eq!(description.device_type, DeviceType::Headset);
        assert_eq!(description.modes.len(), 1);
    }
}
