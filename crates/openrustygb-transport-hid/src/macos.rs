//! macOS backend: `IOHIDDevice` through `hidra`, with no C build step.

use crate::timeout::poll_for;
use std::sync::Arc;
use std::time::Duration;

use hidra::{HidDevice, Hidra, MaybeFuture};
use openrustygb_driver_api::HidEndpointInfo;

use crate::HidTransportError;

pub(crate) type BackendError = hidra::HidError;

pub(crate) fn enumerate() -> Result<Vec<HidEndpointInfo>, HidTransportError> {
    let api = Hidra::new()?;
    Ok(api.device_list().map(to_endpoint_info).collect())
}

fn to_endpoint_info(info: &hidra::DeviceInfo) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::from(info.path().as_bytes()),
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

#[derive(Debug)]
pub(crate) struct Device(HidDevice);

impl Device {
    /// Seizes the device, as `hidapi` does by default. `hidra` defaults to shared.
    pub(crate) fn open(previously_seen: &HidEndpointInfo) -> Result<Self, HidTransportError> {
        let path = std::str::from_utf8(previously_seen.path_bytes())
            .map_err(|_| HidTransportError::InvalidPath)?;
        let api = Hidra::new()?;
        if !api
            .device_list()
            .any(|info| to_endpoint_info(info) == *previously_seen)
        {
            return Err(HidTransportError::EndpointChanged);
        }

        api.set_open_exclusive(true);
        let device = api.open_path(path).wait()?;
        // An open handle reports its primary usage only. The usage pair was
        // checked above, so compare every other field against the handle.
        let mut opened = to_endpoint_info(&device.get_device_info().wait()?);
        opened.usage_page = previously_seen.usage_page;
        opened.usage = previously_seen.usage;
        if opened != *previously_seen {
            return Err(HidTransportError::EndpointChanged);
        }
        Ok(Self(device))
    }

    pub(crate) fn get_input_report(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_input_report(report).wait()?)
    }

    pub(crate) fn get_report_descriptor(&self, buf: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_report_descriptor(buf).wait()?)
    }

    pub(crate) fn send_feature_report(&self, report: &[u8]) -> Result<(), HidTransportError> {
        Ok(self.0.send_feature_report(report).wait()?)
    }

    pub(crate) fn get_feature_report(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.get_feature_report(report).wait()?)
    }

    pub(crate) fn write(&self, report: &[u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.write(report).wait()?)
    }

    pub(crate) fn read(&self, report: &mut [u8]) -> Result<usize, HidTransportError> {
        Ok(self.0.read(report).wait()?)
    }

    /// Returns `Ok(0)` when no report arrives in time. A negative timeout
    /// blocks, as in `hidapi`.
    pub(crate) fn read_timeout(
        &self,
        report: &mut [u8],
        timeout_ms: i32,
    ) -> Result<usize, HidTransportError> {
        let Ok(timeout_ms) = u64::try_from(timeout_ms) else {
            return self.read(report);
        };
        match poll_for(self.0.read(report), Duration::from_millis(timeout_ms)) {
            Some(result) => Ok(result?),
            None => Ok(0),
        }
    }
}
