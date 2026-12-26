//! Windows and Linux backend: the Rust implementations inside `hidapi`.

use std::ffi::CString;
use std::sync::Arc;

use hidapi::{HidApi, HidDevice};
use openrustygb_driver_api::HidEndpointInfo;

use crate::HidTransportError;

pub(crate) type BackendError = hidapi::HidError;

pub(crate) fn enumerate() -> Result<Vec<HidEndpointInfo>, HidTransportError> {
    let api = HidApi::new()?;
    Ok(api.device_list().map(to_endpoint_info).collect())
}

fn to_endpoint_info(info: &hidapi::DeviceInfo) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::from(info.path().to_bytes()),
        info.vendor_id(),
        info.product_id(),
        info.interface_number(),
        info.usage_page(),
        info.usage(),
        info.manufacturer_string().map(Arc::from),
        info.product_string().map(Arc::from),
        info.serial_number().map(Arc::from),
    )
    .with_release_number(info.release_number())
}

/// Opens an endpoint only if it is listed both before and after the open.
///
/// Linux reuses `/dev/hidrawN` numbers after an unplug, and an open handle
/// reports only the first usage of its descriptor. The kernel keeps the number
/// reserved while the handle is open, so a second listing with the approved
/// identity describes the node that was opened.
#[cfg(any(not(windows), test))]
fn open_checked<D>(
    previously_seen: &HidEndpointInfo,
    mut list: impl FnMut() -> Result<Vec<HidEndpointInfo>, HidTransportError>,
    open: impl FnOnce() -> Result<D, HidTransportError>,
) -> Result<D, HidTransportError> {
    if !list()?.contains(previously_seen) {
        return Err(HidTransportError::EndpointChanged);
    }
    let device = open()?;
    if !list()?.contains(previously_seen) {
        return Err(HidTransportError::EndpointChanged);
    }
    Ok(device)
}

#[derive(Debug)]
pub(crate) struct Device(HidDevice);

impl Device {
    #[cfg(not(windows))]
    pub(crate) fn open(previously_seen: &HidEndpointInfo) -> Result<Self, HidTransportError> {
        let path = CString::new(previously_seen.path_bytes())
            .map_err(|_| HidTransportError::InvalidPath)?;
        open_checked(previously_seen, enumerate, || {
            Ok(Self(HidApi::new()?.open_path(&path)?))
        })
    }

    #[cfg(windows)]
    pub(crate) fn open(previously_seen: &HidEndpointInfo) -> Result<Self, HidTransportError> {
        let path = CString::new(previously_seen.path_bytes())
            .map_err(|_| HidTransportError::InvalidPath)?;
        let api = HidApi::new()?;
        if !api
            .device_list()
            .any(|info| to_endpoint_info(info) == *previously_seen)
        {
            return Err(HidTransportError::EndpointChanged);
        }

        let device = api.open_path(&path)?;
        // Windows exposes the collection identity from the actual open handle.
        // Catch a path reused between enumeration and open before allowing I/O.
        if to_endpoint_info(&device.get_device_info()?) != *previously_seen {
            return Err(HidTransportError::EndpointChanged);
        }
        Ok(Self(device))
    }

    #[cfg(not(windows))]
    pub(crate) fn get_input_report(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_input_report(report)?)
    }

    #[cfg(windows)]
    #[allow(clippy::unused_self)]
    pub(crate) fn get_input_report(&self, _report: &mut [u8]) -> Result<usize, HidTransportError> {
        Err(HidTransportError::InputReportUnsupported)
    }

    pub(crate) fn get_report_descriptor(&self, buf: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_report_descriptor(buf)?)
    }

    pub(crate) fn send_feature_report(&self, report: &[u8]) -> Result<(), HidTransportError> {
        Ok(self.0.send_feature_report(report)?)
    }

    pub(crate) fn get_feature_report(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_feature_report(report)?)
    }

    pub(crate) fn write(&self, report: &[u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.write(report)?)
    }

    pub(crate) fn read(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.read(report)?)
    }

    pub(crate) fn read_timeout(
        &self,
        report: &mut [u8],
        timeout_ms: i32,
    ) -> Result<usize, HidTransportError> {
        Ok(self.0.read_timeout(report, timeout_ms)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::haste2_endpoint;

    fn open_with(
        listings: [Vec<HidEndpointInfo>; 2],
        opened: &mut bool,
    ) -> Result<(), HidTransportError> {
        let mut listings = listings.into_iter();
        open_checked(
            &haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0xFF00),
            || Ok(listings.next().expect("listed at most twice")),
            || {
                *opened = true;
                Ok(())
            },
        )
    }

    #[test]
    fn opens_when_the_endpoint_is_listed_before_and_after() {
        // The approved usage need not be the first one on the node.
        let listing = vec![
            haste2_endpoint(b"/dev/hidraw2", 0x000C, 0x0001),
            haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0xFF00),
        ];
        let mut opened = false;
        assert!(open_with([listing.clone(), listing], &mut opened).is_ok());
        assert!(opened);
    }

    #[test]
    fn refuses_a_node_that_was_unplugged_or_reused_during_open() {
        let seen = haste2_endpoint(b"/dev/hidraw2", 0xFF90, 0xFF00);
        let mut other_interface = seen.clone();
        other_interface.interface_number = 0;
        let mut other_serial = seen.clone();
        other_serial.serial_number = Some(Arc::from("other"));
        let moved = haste2_endpoint(b"/dev/hidraw7", 0xFF90, 0xFF00);
        for after in [
            vec![],
            vec![other_interface],
            vec![other_serial],
            vec![moved],
        ] {
            let mut opened = false;
            assert!(matches!(
                open_with([vec![seen.clone()], after], &mut opened),
                Err(HidTransportError::EndpointChanged)
            ));
            assert!(opened);
        }
    }

    #[test]
    fn never_opens_an_endpoint_missing_from_the_first_listing() {
        let mut opened = false;
        assert!(matches!(
            open_with([vec![], vec![]], &mut opened),
            Err(HidTransportError::EndpointChanged)
        ));
        assert!(!opened);
    }
}
