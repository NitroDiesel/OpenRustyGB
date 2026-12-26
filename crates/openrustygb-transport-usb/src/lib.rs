#![forbid(unsafe_code)]

//! USB interrupt, bulk, and control transfers through `nusb`, without a C library.
//!
//! On Windows only `WinUSB` interfaces can be claimed. An interface bound to another driver
//! is refused with the operating system's reason.

use std::fmt;
use std::thread;
use std::time::{Duration, Instant};

use nusb::descriptors::TransferType;
use nusb::transfer::{
    Buffer, Bulk, BulkOrInterrupt, Completion, ControlIn, ControlOut as ControlOutSetup,
    ControlType, EndpointDirection, In, Interrupt, Out, Recipient, TransferError,
};
use nusb::{Device, DeviceInfo, Endpoint, ErrorKind, Interface, MaybeFuture};
use openrustygb_driver_api::{BulkIo, ControlIo, ControlOut, DeviceReset, InterruptOut};

pub const INTERRUPT_TIMEOUT: Duration = Duration::from_millis(100);
pub const BULK_TIMEOUT: Duration = Duration::from_secs(1);

const DIRECTION_IN: u8 = 0x80;
const REENUMERATION_TIMEOUT: Duration = Duration::from_secs(10);
const REENUMERATION_POLL: Duration = Duration::from_millis(50);
const COMPLETION_SETTLE: Duration = Duration::from_millis(5);
const RELEASE_TIMEOUT: Duration = Duration::from_millis(250);
/// How long macOS gets to configure a returned device before its old configuration is restored.
const CONFIGURE_SETTLE: Duration = Duration::from_secs(1);
/// `kIOReturnNoResources`, which `IOKit` also returns while a new service is still starting.
const IO_RETURN_NO_RESOURCES: u32 = 0xE000_02BE;
/// `kIOReturnNoDevice`.
const IO_RETURN_NO_DEVICE: u32 = 0xE000_02C0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UsbIdentity {
    pub vendor_id: u16,
    pub product_id: u16,
    /// Bus number from the operating system on Linux and macOS. Windows has no numeric bus
    /// identity, so this is a one-based ordinal over its root hubs. Zero means unknown.
    pub bus: u8,
    pub address: u8,
}

#[derive(Debug)]
pub enum UsbError {
    /// Enumeration, open, claim, or reset failed.
    Transport(nusb::Error),
    /// A submitted transfer failed.
    Transfer(TransferError),
    /// The transfer did not finish within its timeout and was cancelled. Bulk transfers that
    /// moved some data by then return that count instead.
    Timeout,
    /// The device returned more data than the caller's buffer holds.
    Overflow {
        capacity: usize,
        received: usize,
    },
    /// The request cannot be expressed as a valid USB transfer. Nothing was sent.
    InvalidRequest(&'static str),
    /// No claimed interface has this endpoint. Nothing was sent.
    EndpointNotFound(u8),
    /// The interface is no longer claimed because an earlier reset failed.
    NotClaimed,
    /// The device did not return after a reset.
    NotReenumerated,
    NotFound {
        vendor_id: u16,
        product_id: u16,
    },
    Ambiguous {
        vendor_id: u16,
        product_id: u16,
        count: usize,
    },
}

impl fmt::Display for UsbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(formatter, "USB transport failed: {error}"),
            Self::Transfer(error) => write!(formatter, "USB transfer failed: {error}"),
            Self::Timeout => formatter.write_str("USB transfer timed out"),
            Self::Overflow { capacity, received } => write!(
                formatter,
                "USB device returned {received} bytes for a {capacity}-byte read"
            ),
            Self::InvalidRequest(reason) => write!(formatter, "invalid USB request: {reason}"),
            Self::EndpointNotFound(endpoint) => write!(
                formatter,
                "USB endpoint {endpoint:#04X} is not on a claimed interface"
            ),
            Self::NotClaimed => formatter.write_str("USB interface is not claimed"),
            Self::NotReenumerated => {
                formatter.write_str("USB device did not return after the reset")
            }
            Self::NotFound {
                vendor_id,
                product_id,
            } => write!(
                formatter,
                "USB device {vendor_id:04X}:{product_id:04X} was not found"
            ),
            Self::Ambiguous {
                vendor_id,
                product_id,
                count,
            } => write!(
                formatter,
                "{count} USB devices match {vendor_id:04X}:{product_id:04X}; refusing to choose"
            ),
        }
    }
}

impl std::error::Error for UsbError {}

/// Lists USB device identities without opening or claiming any device.
///
/// # Errors
///
/// Returns a transport error when the device list cannot be read.
pub fn enumerate() -> Result<Vec<UsbIdentity>, UsbError> {
    let devices = nusb::list_devices().wait().map_err(UsbError::Transport)?;
    let roots = if cfg!(target_os = "windows") {
        // The bus is display-only, so an unreadable root hub list leaves it unknown.
        nusb::list_buses().wait().map_or_else(
            |_| Vec::new(),
            |buses| ordered_roots(buses.map(|bus| bus.bus_id().to_owned())),
        )
    } else {
        Vec::new()
    };
    Ok(devices
        .map(|device| UsbIdentity {
            vendor_id: device.vendor_id(),
            product_id: device.product_id(),
            bus: if cfg!(target_os = "windows") {
                bus_ordinal(device.bus_id(), &roots)
            } else if cfg!(target_os = "macos") {
                parse_bus(device.bus_id(), 16)
            } else {
                parse_bus(device.bus_id(), 10)
            },
            address: device.device_address(),
        })
        .collect())
}

fn parse_bus(bus_id: &str, radix: u32) -> u8 {
    u8::from_str_radix(bus_id, radix).unwrap_or(0)
}

/// Sorting keeps the ordinal independent of the order in which Windows lists its hubs.
fn ordered_roots(ids: impl Iterator<Item = String>) -> Vec<String> {
    let mut roots: Vec<_> = ids.filter(|root| !root.is_empty()).collect();
    roots.sort_unstable();
    roots.dedup();
    roots
}

fn bus_ordinal(bus_id: &str, roots: &[String]) -> u8 {
    roots
        .binary_search_by(|root| root.as_str().cmp(bus_id))
        .ok()
        .and_then(|index| u8::try_from(index + 1).ok())
        .unwrap_or(0)
}

fn select_unique<T>(mut matches: Vec<T>, vendor_id: u16, product_id: u16) -> Result<T, UsbError> {
    match matches.len() {
        0 => Err(UsbError::NotFound {
            vendor_id,
            product_id,
        }),
        1 => Ok(matches.remove(0)),
        count => Err(UsbError::Ambiguous {
            vendor_id,
            product_id,
            count,
        }),
    }
}

/// One open bulk or interrupt endpoint, independent of its type and direction.
trait Pipe: Send + Sync {
    fn max_packet_size(&self) -> usize;
    fn transfer(&mut self, buffer: Buffer, timeout: Duration) -> Completion;
    fn clear_halt(&mut self) -> Result<(), nusb::Error>;
}

impl<T: BulkOrInterrupt, D: EndpointDirection> Pipe for Endpoint<T, D> {
    fn max_packet_size(&self) -> usize {
        Endpoint::max_packet_size(self)
    }

    fn transfer(&mut self, buffer: Buffer, timeout: Duration) -> Completion {
        self.transfer_blocking(buffer, timeout)
    }

    fn clear_halt(&mut self) -> Result<(), nusb::Error> {
        Endpoint::clear_halt(self).wait()
    }
}

struct OpenPipe {
    address: u8,
    pipe: Box<dyn Pipe>,
    /// Received bytes that did not fit the previous read. Only outlives a read with
    /// `keep_excess`.
    excess: Vec<u8>,
    /// Keep excess bytes for the next read, as `WinUSB` partial reads do, instead of failing.
    keep_excess: bool,
    /// Clear a stall as soon as it is reported, as the `WinUSB` `AUTO_CLEAR_STALL` policy does.
    clear_stalls: bool,
}

impl OpenPipe {
    fn new(address: u8, pipe: Box<dyn Pipe>) -> Self {
        Self {
            address,
            pipe,
            excess: Vec::new(),
            keep_excess: cfg!(target_os = "windows"),
            clear_stalls: cfg!(target_os = "windows"),
        }
    }

    /// With `keep_partial`, a timeout after some data has moved is a short transfer, as it was
    /// for the bulk methods of `rusb`. Its interrupt methods reported every timeout as an error.
    fn run(
        &mut self,
        buffer: Buffer,
        timeout: Duration,
        keep_partial: bool,
    ) -> Result<Completion, UsbError> {
        let completion = self.pipe.transfer(buffer, timeout);
        match completion.status {
            Ok(()) => Ok(completion),
            Err(TransferError::Cancelled) if keep_partial && completion.actual_len > 0 => {
                Ok(completion)
            }
            Err(error) => {
                if self.clear_stalls && error == TransferError::Stall {
                    // The stall is still reported; clearing it only lets the next transfer run.
                    let _ = self.pipe.clear_halt();
                }
                Err(transfer_error(error))
            }
        }
    }

    fn write(
        &mut self,
        data: &[u8],
        timeout: Duration,
        keep_partial: bool,
    ) -> Result<usize, UsbError> {
        self.run(Buffer::from(data), timeout, keep_partial)
            .map(|completion| completion.actual_len)
    }

    /// Reads with bulk semantics: a partial read that times out returns its bytes.
    fn read(&mut self, data: &mut [u8], timeout: Duration) -> Result<usize, UsbError> {
        if self.excess.is_empty() {
            let requested = read_request_len(data.len(), self.pipe.max_packet_size())?;
            let completion = self.run(Buffer::new(requested), timeout, true)?;
            let received = &completion.buffer[..];
            if received.len() > data.len() && !self.keep_excess {
                return Err(UsbError::Overflow {
                    capacity: data.len(),
                    received: received.len(),
                });
            }
            self.excess.extend_from_slice(received);
        }
        let count = self.excess.len().min(data.len());
        data[..count].copy_from_slice(&self.excess[..count]);
        self.excess.drain(..count);
        Ok(count)
    }

    fn recover(&mut self) -> Result<(), UsbError> {
        self.excess.clear();
        self.pipe.clear_halt().map_err(UsbError::Transport)
    }
}

/// `nusb` only accepts IN requests that are whole packets. A short packet still ends the read.
fn read_request_len(len: usize, max_packet_size: usize) -> Result<usize, UsbError> {
    if max_packet_size == 0 {
        return Err(UsbError::InvalidRequest(
            "endpoint reports a zero packet size",
        ));
    }
    len.max(1)
        .checked_next_multiple_of(max_packet_size)
        .filter(|requested| u32::try_from(*requested).is_ok())
        .ok_or(UsbError::InvalidRequest("read is too large"))
}

/// This transport cancels a transfer only when its timeout expires.
fn transfer_error(error: TransferError) -> UsbError {
    match error {
        TransferError::Cancelled => UsbError::Timeout,
        error => UsbError::Transfer(error),
    }
}

fn control_kind(request_type: u8) -> Result<(ControlType, Recipient), UsbError> {
    let control_type = match (request_type >> 5) & 0b11 {
        0 => ControlType::Standard,
        1 => ControlType::Class,
        2 => ControlType::Vendor,
        _ => return Err(UsbError::InvalidRequest("reserved control request type")),
    };
    let recipient = match request_type & 0b1_1111 {
        0 => Recipient::Device,
        1 => Recipient::Interface,
        2 => Recipient::Endpoint,
        3 => Recipient::Other,
        _ => return Err(UsbError::InvalidRequest("reserved control recipient")),
    };
    Ok((control_type, recipient))
}

fn control_out_setup(
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    data: &[u8],
) -> Result<ControlOutSetup<'_>, UsbError> {
    if request_type & DIRECTION_IN != 0 {
        return Err(UsbError::InvalidRequest(
            "control write has an IN request type",
        ));
    }
    if u16::try_from(data.len()).is_err() {
        return Err(UsbError::InvalidRequest("control payload is too large"));
    }
    let (control_type, recipient) = control_kind(request_type)?;
    Ok(ControlOutSetup {
        control_type,
        recipient,
        request,
        value,
        index,
        data,
    })
}

fn control_in_setup(
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    len: usize,
) -> Result<ControlIn, UsbError> {
    if request_type & DIRECTION_IN == 0 {
        return Err(UsbError::InvalidRequest(
            "control read has an OUT request type",
        ));
    }
    let length =
        u16::try_from(len).map_err(|_| UsbError::InvalidRequest("control payload is too large"))?;
    let (control_type, recipient) = control_kind(request_type)?;
    Ok(ControlIn {
        control_type,
        recipient,
        request,
        value,
        index,
        length,
    })
}

fn endpoint_type(interface: &Interface, address: u8) -> Option<TransferType> {
    interface
        .descriptor()?
        .endpoints()
        .find(|endpoint| endpoint.address() == address)
        .map(|endpoint| endpoint.transfer_type())
}

/// Opens an endpoint with the type in its descriptor. As with `WinUSB` pipes, callers of the
/// interrupt and bulk methods do not have to match it.
fn open_pipe(
    interface: &Interface,
    address: u8,
    transfer_type: TransferType,
) -> Result<Box<dyn Pipe>, UsbError> {
    fn open<T: BulkOrInterrupt + 'static, D: EndpointDirection + 'static>(
        interface: &Interface,
        address: u8,
    ) -> Result<Box<dyn Pipe>, UsbError> {
        interface
            .endpoint::<T, D>(address)
            .map(|endpoint| Box::new(endpoint) as Box<dyn Pipe>)
            .map_err(UsbError::Transport)
    }
    match (transfer_type, address & DIRECTION_IN != 0) {
        (TransferType::Bulk, false) => open::<Bulk, Out>(interface, address),
        (TransferType::Bulk, true) => open::<Bulk, In>(interface, address),
        (TransferType::Interrupt, false) => open::<Interrupt, Out>(interface, address),
        (TransferType::Interrupt, true) => open::<Interrupt, In>(interface, address),
        _ => Err(UsbError::InvalidRequest(
            "endpoint is neither bulk nor interrupt",
        )),
    }
}

fn claim(device: &Device, interface: u8) -> Result<Interface, nusb::Error> {
    device.detach_and_claim_interface(interface).wait()
}

/// Claims an interface of a newly opened device.
///
/// macOS leaves some devices without a configuration, and those have no interfaces to claim.
/// Select the first configuration only after confirming the device is unconfigured.
fn configure_and_claim(
    info: &DeviceInfo,
    device: &Device,
    interface: u8,
) -> Result<Interface, nusb::Error> {
    match claim(device, interface) {
        Err(error) if cfg!(target_os = "macos") && error.kind() == ErrorKind::NotFound => {
            let Some(&first) = selectable_configurations(info, device).first() else {
                return Err(error);
            };
            device.set_configuration(first).wait()?;
            // IOKit may publish the interface after set_configuration returns.
            let deadline = Instant::now() + CONFIGURE_SETTLE;
            loop {
                match claim(device, interface) {
                    Err(error)
                        if claim_may_recover(error.kind(), error.os_error())
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(REENUMERATION_POLL);
                    }
                    result => return result,
                }
            }
        }
        result => result,
    }
}

/// Configuration values that may be selected on `device`. Empty unless it is unconfigured.
fn selectable_configurations(info: &DeviceInfo, device: &Device) -> Vec<u8> {
    let configured = device.active_configuration().is_ok() || info.interfaces().next().is_some();
    let values = device
        .configurations()
        .map(|configuration| configuration.configuration_value())
        .collect();
    let candidates = unconfigured_values(
        configured,
        device.device_descriptor().num_configurations(),
        values,
    );
    // On macOS nusb 0.2.10 caches zero even when IOKit failed to read the
    // configuration. Require a successful USB GET_CONFIGURATION before changing it.
    #[cfg(target_os = "macos")]
    if !candidates.is_empty() {
        let query = ControlIn {
            control_type: ControlType::Standard,
            recipient: Recipient::Device,
            request: 8,
            value: 0,
            index: 0,
            length: 1,
        };
        if !matches!(
            device
                .control_in(query, INTERRUPT_TIMEOUT)
                .wait()
                .as_deref(),
            Ok([0])
        ) {
            return Vec::new();
        }
    }
    candidates
}

/// `nusb` skips unreadable configuration descriptors. If one is missing, the active
/// configuration may be the missing one, so the device does not count as unconfigured.
fn unconfigured_values(configured: bool, declared: u8, values: Vec<u8>) -> Vec<u8> {
    if configured || values.len() != usize::from(declared) || values.contains(&0) {
        return Vec::new();
    }
    values
}

/// Whether opening a device that just returned from a reset may succeed later. `nusb` reports
/// most `IOKit` open failures as `Other`, including those of a service that is still starting.
fn open_may_recover(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::NotFound | ErrorKind::Disconnected | ErrorKind::Other
    )
}

/// Whether a claim failed because the interface is not published yet or the device left again.
fn claim_may_recover(kind: ErrorKind, os_error: Option<u32>) -> bool {
    matches!(kind, ErrorKind::NotFound | ErrorKind::Disconnected)
        || (kind == ErrorKind::Other
            && matches!(os_error, Some(IO_RETURN_NO_RESOURCES | IO_RETURN_NO_DEVICE)))
}

/// Resets the device port.
///
/// macOS refuses while an interface is claimed, and the completion thread may still be dropping
/// the last reference to one. `nusb` checks this before it sends the reset and reports only this
/// case as `Busy`, so retrying cannot reset the device twice. Linux makes no such check.
fn reset_released(device: &Device) -> Result<(), UsbError> {
    let deadline = Instant::now() + RELEASE_TIMEOUT;
    loop {
        match device.reset().wait() {
            Err(error)
                if cfg!(target_os = "macos")
                    && error.kind() == ErrorKind::Busy
                    && Instant::now() < deadline =>
            {
                thread::sleep(COMPLETION_SETTLE);
            }
            result => return result.map_err(UsbError::Transport),
        }
    }
}

/// One claimed USB interface.
///
/// Fields drop in declaration order. Endpoints and extra interfaces must be released before
/// `interface`, whose release lets the Linux kernel driver bind again.
pub struct UsbInterrupt {
    pipes: Vec<OpenPipe>,
    /// Linux interfaces claimed on first use of one of their endpoints.
    extra_interfaces: Vec<Interface>,
    interface: Option<Interface>,
    device: Option<Device>,
    info: DeviceInfo,
    interface_number: u8,
}

impl fmt::Debug for UsbInterrupt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UsbInterrupt")
            .field("interface", &self.interface_number)
            .finish_non_exhaustive()
    }
}

impl UsbInterrupt {
    /// Opens one matching device, detaches a Linux kernel driver when present, and claims
    /// interface 0.
    ///
    /// # Errors
    ///
    /// Returns not-found, ambiguous-match, or transport errors. This is a write-path open, not a probe.
    pub fn open_unique(vendor_id: u16, product_id: u16) -> Result<Self, UsbError> {
        Self::open_unique_interface(vendor_id, product_id, 0)
    }

    /// Opens one matching device and claims `interface`. Interface 0 is HID on some
    /// devices (Thrustmaster Sol); those families must pass their lighting interface.
    ///
    /// # Errors
    ///
    /// Returns not-found, ambiguous-match, or transport errors. This is a write-path open, not a probe.
    pub fn open_unique_interface(
        vendor_id: u16,
        product_id: u16,
        interface: u8,
    ) -> Result<Self, UsbError> {
        let matches = nusb::list_devices()
            .wait()
            .map_err(UsbError::Transport)?
            .filter(|device| device.vendor_id() == vendor_id && device.product_id() == product_id)
            .collect();
        let info = select_unique(matches, vendor_id, product_id)?;
        let device = info.open().wait().map_err(UsbError::Transport)?;
        // The port may hold a different device than the one that was listed.
        let descriptor = device.device_descriptor();
        if descriptor.vendor_id() != vendor_id || descriptor.product_id() != product_id {
            return Err(UsbError::NotFound {
                vendor_id,
                product_id,
            });
        }
        let claimed =
            configure_and_claim(&info, &device, interface).map_err(UsbError::Transport)?;
        Ok(Self {
            pipes: Vec::new(),
            extra_interfaces: Vec::new(),
            interface: Some(claimed),
            device: Some(device),
            info,
            interface_number: interface,
        })
    }

    fn claimed(&self) -> Result<&Interface, UsbError> {
        self.interface.as_ref().ok_or(UsbError::NotClaimed)
    }

    fn pipe(&mut self, address: u8) -> Result<&mut OpenPipe, UsbError> {
        let open = self.pipes.iter().position(|pipe| pipe.address == address);
        let index = if let Some(index) = open {
            index
        } else {
            let pipe = self.open_endpoint(address)?;
            self.pipes.push(OpenPipe::new(address, pipe));
            self.pipes.len() - 1
        };
        Ok(&mut self.pipes[index])
    }

    fn open_endpoint(&mut self, address: u8) -> Result<Box<dyn Pipe>, UsbError> {
        let claimed = self.claimed()?;
        for interface in std::iter::once(claimed).chain(&self.extra_interfaces) {
            if let Some(transfer_type) = endpoint_type(interface, address) {
                return open_pipe(interface, address, transfer_type);
            }
        }
        // Linux usbfs claims an endpoint's interface on first use. The HYTE CNVS may need this:
        // the driver claims interface 0, but a CDC data endpoint usually is on interface 1.
        if !cfg!(target_os = "linux") {
            return Err(UsbError::EndpointNotFound(address));
        }
        let device = self.device.as_ref().ok_or(UsbError::NotClaimed)?;
        let (number, transfer_type) = device
            .active_configuration()
            .map_err(|error| UsbError::Transport(error.into()))?
            .interface_alt_settings()
            .filter(|setting| setting.alternate_setting() == 0)
            .find_map(|setting| {
                setting
                    .endpoints()
                    .find(|endpoint| endpoint.address() == address)
                    .map(|endpoint| (setting.interface_number(), endpoint.transfer_type()))
            })
            .ok_or(UsbError::EndpointNotFound(address))?;
        // A plain claim: an interface still bound to a kernel driver is refused as busy.
        let interface = device
            .claim_interface(number)
            .wait()
            .map_err(UsbError::Transport)?;
        let pipe = open_pipe(&interface, address, transfer_type)?;
        self.extra_interfaces.push(interface);
        Ok(pipe)
    }

    fn write_pipe(
        &mut self,
        endpoint: u8,
        data: &[u8],
        timeout: Duration,
        keep_partial: bool,
    ) -> Result<usize, UsbError> {
        if endpoint & DIRECTION_IN != 0 {
            return Err(UsbError::InvalidRequest("write to an IN endpoint"));
        }
        if u32::try_from(data.len()).is_err() {
            return Err(UsbError::InvalidRequest("write is too large"));
        }
        self.pipe(endpoint)?.write(data, timeout, keep_partial)
    }

    fn write_setup(
        &mut self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
    ) -> Result<usize, UsbError> {
        let setup = control_out_setup(request_type, request, value, index, data)?;
        self.claimed()?
            .control_out(setup, BULK_TIMEOUT)
            .wait()
            .map_err(transfer_error)?;
        // nusb gives no count here. A successful status stage acknowledges the whole payload.
        Ok(data.len())
    }

    /// Recovers every bulk and interrupt pipe of the claimed interface.
    ///
    /// Transfers here are synchronous, so there is never a pending one to abort. Every pipe is
    /// tried, and the first failure is returned. The previous libusb transport only logged pipe
    /// failures and reported success.
    fn recover_pipes(&mut self) -> Result<(), UsbError> {
        let endpoints: Vec<u8> = self
            .claimed()?
            .descriptor()
            .into_iter()
            .flat_map(|descriptor| descriptor.endpoints())
            .filter(|endpoint| {
                matches!(
                    endpoint.transfer_type(),
                    TransferType::Bulk | TransferType::Interrupt
                )
            })
            .map(|endpoint| endpoint.address())
            .collect();
        let mut result = Ok(());
        for endpoint in endpoints {
            let recovered = self.pipe(endpoint).and_then(OpenPipe::recover);
            result = result.and(recovered);
        }
        result
    }

    fn reset_port(&mut self) -> Result<(), UsbError> {
        // The interface must be released first. Otherwise Linux unbinds it during the reset and
        // macOS refuses the reset.
        self.pipes.clear();
        self.extra_interfaces.clear();
        if let Some(interface) = self.interface.take()
            && interface.release().wait().is_err()
        {
            // The completion thread still holds its last reference and is about to drop it.
            thread::sleep(COMPLETION_SETTLE);
        }
        let device = self.device.take().ok_or(UsbError::NotClaimed)?;
        let configuration = device
            .active_configuration()
            .ok()
            .map(|active| active.configuration_value());
        reset_released(&device)?;
        let (device, interface) = if cfg!(target_os = "macos") {
            // macOS replaces the device object, so the old handle is dead.
            drop(device);
            self.reopen(configuration)?
        } else {
            let interface = claim(&device, self.interface_number).map_err(UsbError::Transport)?;
            (device, interface)
        };
        self.interface = Some(interface);
        self.device = Some(device);
        Ok(())
    }

    /// Waits for the same device to return on the same port under a new system identity, then
    /// claims its interface. Failures of a device that is still starting are retried until the
    /// deadline. Every attempt checks the identity again.
    ///
    /// If macOS leaves the device unconfigured, the `configuration` it had before the reset is
    /// restored, at most once.
    fn reopen(&mut self, configuration: Option<u8>) -> Result<(Device, Interface), UsbError> {
        let deadline = Instant::now() + REENUMERATION_TIMEOUT;
        let mut restore = configuration;
        let mut unconfigured_since = None;
        loop {
            let mut failure = UsbError::NotReenumerated;
            let mut returned = nusb::list_devices()
                .wait()
                .map_err(UsbError::Transport)?
                .filter(|device| {
                    device.id() != self.info.id()
                        && device.vendor_id() == self.info.vendor_id()
                        && device.product_id() == self.info.product_id()
                        && device.device_version() == self.info.device_version()
                        && device.serial_number() == self.info.serial_number()
                        && device.bus_id() == self.info.bus_id()
                        && !device.port_chain().is_empty()
                        && device.port_chain() == self.info.port_chain()
                });
            if let Some(info) = returned.next() {
                if returned.next().is_some() {
                    return Err(UsbError::Ambiguous {
                        vendor_id: self.info.vendor_id(),
                        product_id: self.info.product_id(),
                        count: 2 + returned.count(),
                    });
                }
                drop(returned);
                match info.open().wait() {
                    Ok(device) => {
                        let descriptor = device.device_descriptor();
                        if descriptor.vendor_id() != info.vendor_id()
                            || descriptor.product_id() != info.product_id()
                            || descriptor.device_version() != info.device_version()
                        {
                            return Err(UsbError::NotReenumerated);
                        }
                        let mut claimed = claim(&device, self.interface_number);
                        if matches!(&claimed, Err(error) if error.kind() == ErrorKind::NotFound) {
                            let selectable = selectable_configurations(&info, &device);
                            if selectable.is_empty() {
                                unconfigured_since = None;
                            } else if unconfigured_since
                                .get_or_insert_with(Instant::now)
                                .elapsed()
                                >= CONFIGURE_SETTLE
                                && let Some(value) =
                                    restore.take_if(|value| selectable.contains(value))
                            {
                                device
                                    .set_configuration(value)
                                    .wait()
                                    .map_err(UsbError::Transport)?;
                                claimed = claim(&device, self.interface_number);
                            }
                        }
                        match claimed {
                            Ok(interface) => {
                                self.info = info;
                                return Ok((device, interface));
                            }
                            Err(error) => {
                                let retry = claim_may_recover(error.kind(), error.os_error());
                                failure = UsbError::Transport(error);
                                if !retry {
                                    return Err(failure);
                                }
                            }
                        }
                    }
                    Err(error) => {
                        let retry = open_may_recover(error.kind());
                        failure = UsbError::Transport(error);
                        if !retry {
                            return Err(failure);
                        }
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(failure);
            }
            thread::sleep(REENUMERATION_POLL);
        }
    }
}

impl InterruptOut for UsbInterrupt {
    type Error = UsbError;

    fn write_interrupt(&mut self, endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
        self.write_pipe(endpoint, data, INTERRUPT_TIMEOUT, false)
    }
}

impl BulkIo for UsbInterrupt {
    type Error = UsbError;

    fn write_bulk(&mut self, endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
        self.write_pipe(endpoint, data, BULK_TIMEOUT, true)
    }

    fn read_bulk(&mut self, endpoint: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
        if endpoint & DIRECTION_IN == 0 {
            return Err(UsbError::InvalidRequest("read from an OUT endpoint"));
        }
        self.pipe(endpoint)?.read(data, BULK_TIMEOUT)
    }
}

impl ControlOut for UsbInterrupt {
    type Error = UsbError;

    fn write_control(
        &mut self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
    ) -> Result<(), Self::Error> {
        self.write_setup(request_type, request, value, index, &[])
            .map(|_| ())
    }
}

impl ControlIo for UsbInterrupt {
    type Error = UsbError;

    fn write_control_data(
        &mut self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
    ) -> Result<usize, Self::Error> {
        self.write_setup(request_type, request, value, index, data)
    }

    fn read_control_data(
        &mut self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &mut [u8],
    ) -> Result<usize, Self::Error> {
        let capacity = data.len();
        let setup = control_in_setup(request_type, request, value, index, capacity)?;
        let received = self
            .claimed()?
            .control_in(setup, BULK_TIMEOUT)
            .wait()
            .map_err(transfer_error)?;
        data.get_mut(..received.len())
            .ok_or(UsbError::Overflow {
                capacity,
                received: received.len(),
            })?
            .copy_from_slice(&received);
        Ok(received.len())
    }
}

impl DeviceReset for UsbInterrupt {
    type Error = UsbError;

    /// Resets the device port on Linux and macOS, then claims the interface again.
    ///
    /// `WinUSB` has no port reset. On Windows this resets the interface's pipes and drops
    /// buffered input, which is all the previous libusb transport did for `WinUSB` devices.
    /// The device itself is not reset there. Unlike libusb, which ignored pipe failures, this
    /// returns an error if any pipe could not be reset.
    fn reset_device(&mut self) -> Result<(), Self::Error> {
        if cfg!(target_os = "windows") {
            self.recover_pipes()
        } else {
            self.reset_port()
        }
    }
}

#[cfg(test)]
mod tests;
