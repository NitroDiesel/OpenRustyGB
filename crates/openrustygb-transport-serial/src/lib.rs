#![forbid(unsafe_code)]

use std::fmt;
use std::io::{Read, Write};
use std::time::Duration;

use openrustygb_driver_api::SerialIo;
use serialport::{ClearBuffer, SerialPort, SerialPortType};
pub use serialport::{DataBits, FlowControl, Parity, StopBits};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SerialEndpointInfo {
    pub port_name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SerialConfig {
    pub baud_rate: u32,
    pub data_bits: DataBits,
    pub parity: Parity,
    pub stop_bits: StopBits,
    pub flow_control: FlowControl,
    pub timeout: Duration,
}

impl SerialConfig {
    #[must_use]
    pub const fn new(baud_rate: u32) -> Self {
        Self {
            baud_rate,
            data_bits: DataBits::Eight,
            parity: Parity::None,
            stop_bits: StopBits::One,
            flow_control: FlowControl::None,
            timeout: Duration::from_millis(100),
        }
    }

    #[must_use]
    pub const fn with_stop_bits(mut self, stop_bits: StopBits) -> Self {
        self.stop_bits = stop_bits;
        self
    }

    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[derive(Debug)]
pub enum SerialTransportError {
    Serial(serialport::Error),
    Io(std::io::Error),
    EndpointChanged,
}

impl fmt::Display for SerialTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serial(error) => write!(f, "serial operation failed: {error}"),
            Self::Io(error) => write!(f, "serial I/O failed: {error}"),
            Self::EndpointChanged => {
                f.write_str("serial endpoint no longer matches the approved USB device")
            }
        }
    }
}

impl std::error::Error for SerialTransportError {}

impl From<serialport::Error> for SerialTransportError {
    fn from(value: serialport::Error) -> Self {
        Self::Serial(value)
    }
}

impl From<std::io::Error> for SerialTransportError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Debug, Default)]
pub struct SerialInventory;

impl SerialInventory {
    /// Enumerates serial port names without opening them or changing control
    /// lines. This supports settings-driven serial families with no USB ID.
    ///
    /// # Errors
    /// Returns the platform serial enumeration error.
    pub fn port_names() -> Result<Vec<String>, SerialTransportError> {
        Ok(serialport::available_ports()?
            .into_iter()
            .map(|port| port.port_name)
            .collect())
    }

    /// Enumerates USB serial ports with the exact VID/PID pair without opening
    /// any port or changing a control line.
    ///
    /// # Errors
    /// Returns the platform serial enumeration error.
    pub fn usb_matching(
        vendor_id: u16,
        product_id: u16,
    ) -> Result<Vec<SerialEndpointInfo>, SerialTransportError> {
        Ok(serialport::available_ports()?
            .into_iter()
            .filter_map(|port| match port.port_type {
                SerialPortType::UsbPort(usb) if usb.vid == vendor_id && usb.pid == product_id => {
                    Some(SerialEndpointInfo {
                        port_name: port.port_name,
                        vendor_id: usb.vid,
                        product_id: usb.pid,
                        serial_number: usb.serial_number,
                        manufacturer: usb.manufacturer,
                        product: usb.product,
                    })
                }
                _ => None,
            })
            .collect())
    }
}

pub struct SerialConnection {
    endpoint: SerialEndpointInfo,
    port: Box<dyn SerialPort>,
}

pub struct NamedSerialConnection {
    port_name: String,
    port: Box<dyn SerialPort>,
}

impl fmt::Debug for NamedSerialConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedSerialConnection")
            .field("port_name", &self.port_name)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for SerialConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SerialConnection")
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl SerialConnection {
    /// Re-enumerates the approved USB serial endpoint immediately before open.
    ///
    /// # Errors
    /// Returns [`SerialTransportError::EndpointChanged`] when the approved port
    /// disappeared or changed identity, otherwise the serial open/config error.
    pub fn open_matching(
        previously_seen: &SerialEndpointInfo,
        config: SerialConfig,
    ) -> Result<Self, SerialTransportError> {
        let exact =
            SerialInventory::usb_matching(previously_seen.vendor_id, previously_seen.product_id)?
                .into_iter()
                .find(|endpoint| endpoint.port_name == previously_seen.port_name)
                .ok_or(SerialTransportError::EndpointChanged)?;

        let port = serialport::new(&exact.port_name, config.baud_rate)
            .data_bits(config.data_bits)
            .parity(config.parity)
            .stop_bits(config.stop_bits)
            .flow_control(config.flow_control)
            .timeout(config.timeout)
            .open()?;
        Ok(Self {
            endpoint: exact,
            port,
        })
    }

    #[must_use]
    pub fn endpoint(&self) -> &SerialEndpointInfo {
        &self.endpoint
    }
}

impl NamedSerialConnection {
    /// Opens an explicitly configured arbitrary serial port. This path is for
    /// protocols such as `OpenDMX` whose upstream detector is settings-driven
    /// rather than USB VID/PID-driven.
    ///
    /// # Errors
    /// Returns the platform serial open/configuration error.
    pub fn open(port_name: &str, config: SerialConfig) -> Result<Self, SerialTransportError> {
        let port = serialport::new(port_name, config.baud_rate)
            .data_bits(config.data_bits)
            .parity(config.parity)
            .stop_bits(config.stop_bits)
            .flow_control(config.flow_control)
            .timeout(config.timeout)
            .open()?;
        Ok(Self {
            port_name: port_name.to_owned(),
            port,
        })
    }

    #[must_use]
    pub fn port_name(&self) -> &str {
        &self.port_name
    }
}

fn emit_break(port: &mut dyn SerialPort) -> Result<(), SerialTransportError> {
    port.set_break()?;
    std::thread::sleep(Duration::from_millis(1));
    port.clear_break()?;
    Ok(())
}

impl SerialIo for SerialConnection {
    type Error = SerialTransportError;

    fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
        self.port.write(bytes).map_err(Into::into)
    }

    fn read_serial(&mut self, bytes: &mut [u8]) -> Result<usize, Self::Error> {
        self.port.read(bytes).map_err(Into::into)
    }

    fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
        self.port.clear(ClearBuffer::Input).map_err(Into::into)
    }

    fn set_serial_dtr(&mut self, level: bool) -> Result<(), Self::Error> {
        self.port
            .write_data_terminal_ready(level)
            .map_err(Into::into)
    }

    fn set_serial_rts(&mut self, level: bool) -> Result<(), Self::Error> {
        self.port.write_request_to_send(level).map_err(Into::into)
    }

    fn send_serial_break(&mut self) -> Result<(), Self::Error> {
        emit_break(self.port.as_mut())
    }
}

impl SerialIo for NamedSerialConnection {
    type Error = SerialTransportError;

    fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
        self.port.write(bytes).map_err(Into::into)
    }

    fn read_serial(&mut self, bytes: &mut [u8]) -> Result<usize, Self::Error> {
        self.port.read(bytes).map_err(Into::into)
    }

    fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
        self.port.clear(ClearBuffer::Input).map_err(Into::into)
    }

    fn set_serial_dtr(&mut self, level: bool) -> Result<(), Self::Error> {
        self.port
            .write_data_terminal_ready(level)
            .map_err(Into::into)
    }

    fn set_serial_rts(&mut self, level: bool) -> Result<(), Self::Error> {
        self.port.write_request_to_send(level).map_err(Into::into)
    }

    fn send_serial_break(&mut self) -> Result<(), Self::Error> {
        emit_break(self.port.as_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_native_common_eight_n_one_shape() {
        let config = SerialConfig::new(115_200);
        assert_eq!(config.baud_rate, 115_200);
        assert_eq!(config.data_bits, DataBits::Eight);
        assert_eq!(config.parity, Parity::None);
        assert_eq!(config.stop_bits, StopBits::One);
        assert_eq!(config.flow_control, FlowControl::None);
        assert_eq!(config.timeout, Duration::from_millis(100));
    }

    #[test]
    fn two_stop_bits_and_timeout_are_explicitly_configurable() {
        let config = SerialConfig::new(250_000)
            .with_stop_bits(StopBits::Two)
            .with_timeout(Duration::from_millis(250));
        assert_eq!(config.stop_bits, StopBits::Two);
        assert_eq!(config.timeout, Duration::from_millis(250));
    }
}
