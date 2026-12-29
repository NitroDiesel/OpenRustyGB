#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_driver_api::{
    ExactHidMatch, FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, InputReader,
    OutputReport, OutputWriter, PendingInputReader, TimedInputReader,
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod timeout;
#[cfg(target_os = "macos")]
use macos as backend;
#[cfg(not(target_os = "macos"))]
mod native;
#[cfg(not(target_os = "macos"))]
use native as backend;

/// Native `HID_API_MAX_REPORT_DESCRIPTOR_SIZE`.
pub const REPORT_DESCRIPTOR_MAX_LEN: usize = 4096;

#[derive(Debug)]
pub enum HidTransportError {
    Hid(backend::BackendError),
    InvalidPath,
    EndpointChanged,
    InputReportUnsupported,
}

impl fmt::Display for HidTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hid(error) => write!(f, "HID operation failed: {error}"),
            Self::InvalidPath => f.write_str("HID path contains an interior NUL byte"),
            Self::InputReportUnsupported => f.write_str(
                "HID input control transfers are unavailable on the Windows native backend",
            ),
            Self::EndpointChanged => {
                f.write_str("HID endpoint no longer matches the exact approved interface")
            }
        }
    }
}

impl std::error::Error for HidTransportError {}

impl From<backend::BackendError> for HidTransportError {
    fn from(value: backend::BackendError) -> Self {
        Self::Hid(value)
    }
}

#[derive(Debug, Default)]
pub struct HidInventory;

impl HidInventory {
    /// Enumerates HID metadata only. The OS backend may use metadata handles.
    /// No report session is opened and no reports are written.
    ///
    /// # Errors
    ///
    /// Returns [`HidTransportError`] if the platform HID inventory cannot be created.
    pub fn enumerate() -> Result<Vec<HidEndpointInfo>, HidTransportError> {
        Ok(distinct(backend::enumerate()?))
    }
}

/// Drops entries that repeat an earlier one in every field, including the path.
///
/// `hidapi` on Linux lists a node once per collection, nested ones included, so
/// one endpoint can appear twice and look ambiguous to an exact matcher. Two
/// devices always differ in path, so real ambiguity is preserved.
fn distinct(endpoints: Vec<HidEndpointInfo>) -> Vec<HidEndpointInfo> {
    let mut kept: Vec<HidEndpointInfo> = Vec::with_capacity(endpoints.len());
    for endpoint in endpoints {
        if !kept.contains(&endpoint) {
            kept.push(endpoint);
        }
    }
    kept
}

#[derive(Debug)]
pub struct HidOutput<const N: usize> {
    device: backend::Device,
}

impl<const N: usize> HidOutput<N> {
    /// Check before opening any transaction that requires HID `GET_REPORT` (Input).
    ///
    /// # Errors
    ///
    /// The native Windows backend has no input control transfer API. Interrupt
    /// reads and feature reports are different operations and cannot replace it.
    pub const fn require_input_report_support() -> Result<(), HidTransportError> {
        if cfg!(windows) {
            Err(HidTransportError::InputReportUnsupported)
        } else {
            Ok(())
        }
    }

    /// Re-enumerates and revalidates every approved field immediately before opening.
    ///
    /// # Errors
    ///
    /// Returns [`HidTransportError::EndpointChanged`] if any identity field or
    /// path differs, or another [`HidTransportError`] if opening fails.
    pub fn open_exact(
        previously_seen: &HidEndpointInfo,
        approved: ExactHidMatch,
    ) -> Result<Self, HidTransportError> {
        Self::open_matching(previously_seen, approved.into())
    }

    /// Re-enumerates and checks the full previously selected identity, including
    /// serial and release when available, even for a less specific matcher.
    ///
    /// # Errors
    ///
    /// Returns [`HidTransportError::EndpointChanged`] if the endpoint no longer
    /// matches or another [`HidTransportError`] if opening fails.
    pub fn open_matching(
        previously_seen: &HidEndpointInfo,
        approved: HidDeviceMatch,
    ) -> Result<Self, HidTransportError> {
        if !approved.matches(previously_seen) {
            return Err(HidTransportError::EndpointChanged);
        }

        let device = backend::Device::open(previously_seen)?;
        Ok(Self { device })
    }

    /// Reads one input report with `hid_get_input_report`.
    ///
    /// This is not an interrupt `hid_read` and not a feature-report read.
    ///
    /// # Errors
    ///
    /// Returns the HID transport error when the control transfer fails.
    pub fn get_input_report<const REPORT_N: usize>(
        &mut self,
        report: &mut [u8; REPORT_N],
    ) -> Result<usize, HidTransportError> {
        self.device.get_input_report(report)
    }

    /// Copies the HID report descriptor with `hid_get_report_descriptor`.
    ///
    /// Native `LampArray` uses a 4096-byte buffer (`HID_API_MAX_REPORT_DESCRIPTOR_SIZE`).
    ///
    /// # Errors
    ///
    /// Returns the HID transport error when the descriptor cannot be read.
    pub fn get_report_descriptor(&self, buf: &mut [u8]) -> Result<usize, HidTransportError> {
        self.device.get_report_descriptor(buf)
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> FeatureWriter<REPORT_N> for HidOutput<OPEN_N> {
    type Error = HidTransportError;

    fn send_feature_report(&mut self, report: &OutputReport<REPORT_N>) -> Result<(), Self::Error> {
        self.device.send_feature_report(report.as_bytes())
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> FeatureReader<REPORT_N> for HidOutput<OPEN_N> {
    type Error = HidTransportError;

    fn get_feature_report(&mut self, report: &mut [u8; REPORT_N]) -> Result<usize, Self::Error> {
        self.device.get_feature_report(report)
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> OutputWriter<REPORT_N> for HidOutput<OPEN_N> {
    type Error = HidTransportError;

    fn write_output(&mut self, report: &OutputReport<REPORT_N>) -> Result<usize, Self::Error> {
        self.device.write(report.as_bytes())
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> InputReader<REPORT_N> for HidOutput<OPEN_N> {
    type Error = HidTransportError;

    fn read_input(&mut self, report: &mut [u8; REPORT_N]) -> Result<usize, Self::Error> {
        self.device.read(report)
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> PendingInputReader<REPORT_N>
    for HidOutput<OPEN_N>
{
    type Error = HidTransportError;

    fn read_pending(&mut self, report: &mut [u8; REPORT_N]) -> Result<usize, Self::Error> {
        self.device.read_timeout(report, 0)
    }
}

impl<const OPEN_N: usize, const REPORT_N: usize> TimedInputReader<REPORT_N> for HidOutput<OPEN_N> {
    type Error = HidTransportError;

    fn read_input_timeout(
        &mut self,
        report: &mut [u8; REPORT_N],
        timeout_ms: i32,
    ) -> Result<usize, Self::Error> {
        self.device.read_timeout(report, timeout_ms)
    }
}

impl<const OPEN: usize> openrustygb_driver_api::LightingIo for HidOutput<OPEN> {
    fn output<const N: usize>(&mut self, bytes: [u8; N]) -> std::io::Result<()> {
        openrustygb_driver_api::write_exact(self, &OutputReport::from_array(bytes))
            .map_err(std::io::Error::other)
    }
    fn feature<const N: usize>(&mut self, bytes: [u8; N]) -> std::io::Result<()> {
        self.send_feature_report(&OutputReport::from_array(bytes))
            .map_err(std::io::Error::other)
    }
    fn get<const N: usize>(&mut self, id: u8) -> std::io::Result<[u8; N]> {
        let mut report = [0; N];
        let Some(first) = report.first_mut() else {
            return Err(std::io::Error::other("empty feature report"));
        };
        *first = id;
        let n = self
            .get_feature_report(&mut report)
            .map_err(std::io::Error::other)?;
        if n != N || report[0] != id {
            return Err(std::io::Error::other(
                "unexpected feature report length or ID",
            ));
        }
        Ok(report)
    }
    fn read<const N: usize>(&mut self, buf: &mut [u8; N], ms: i32) -> std::io::Result<usize> {
        self.read_input_timeout(buf, ms)
            .map_err(std::io::Error::other)
    }
    fn delay(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    pub(crate) fn haste2_endpoint(path: &[u8], usage_page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(path),
            0x03F0,
            0x0B97,
            2,
            usage_page,
            usage,
            None,
            None,
            None,
        )
        .with_release_number(0x1111)
    }

    #[test]
    fn repeated_collections_on_one_node_are_listed_once() {
        let vendor = haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0xFF00);
        let other_usage = haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0x0001);
        assert_eq!(
            distinct(vec![vendor.clone(), other_usage.clone(), vendor.clone()]),
            [vendor, other_usage]
        );
    }

    #[test]
    fn two_identical_mice_stay_ambiguous() {
        let first = haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0xFF00);
        let second = haste2_endpoint(b"/dev/hidraw5", 0xFF90, 0xFF00);
        assert_eq!(
            distinct(vec![first.clone(), second.clone()]),
            [first, second]
        );
    }
}
