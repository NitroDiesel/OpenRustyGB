//! Count and transport failures for Cooler Master direct updates.

use std::fmt;

/// `colors.len()` was not the fixed direct LED count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCount {}

/// Rejected before any HID write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    ColorCount(ColorCount),
    /// Small ARGB accepts `1..=max` LEDs.
    LedCount {
        max: usize,
        actual: usize,
    },
    /// One ARGB header is outside `0..=max`.
    PortLedCount {
        port: usize,
        max: usize,
        actual: usize,
    },
    /// One Gen2 channel is outside `0..=max`.
    ChannelLedCount {
        channel: usize,
        max: usize,
        actual: usize,
    },
    /// Mouse PID is not MM530, MM720, or MM730. Commented MM531 is rejected here.
    MouseProduct(u16),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::LedCount { max, actual } => {
                write!(formatter, "LED count {actual} is outside 1..={max}")
            }
            Self::PortLedCount { port, max, actual } => {
                write!(
                    formatter,
                    "ARGB port {port} LED count {actual} is outside 0..={max}"
                )
            }
            Self::ChannelLedCount {
                channel,
                max,
                actual,
            } => write!(
                formatter,
                "ARGB Gen2 channel {channel} LED count {actual} is outside 0..={max}"
            ),
            Self::MouseProduct(product_id) => {
                write!(
                    formatter,
                    "unsupported Cooler Master mouse PID {product_id:04X}"
                )
            }
        }
    }
}

impl std::error::Error for ProtocolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ColorCount(error) => Some(error),
            Self::LedCount { .. }
            | Self::PortLedCount { .. }
            | Self::ChannelLedCount { .. }
            | Self::MouseProduct(_) => None,
        }
    }
}

impl From<ColorCount> for ProtocolError {
    fn from(value: ColorCount) -> Self {
        Self::ColorCount(value)
    }
}

/// Direct apply failed. Protocol failures happen before the first write.
#[derive(Debug)]
pub enum ApplyError<E> {
    Protocol(ProtocolError),
    ShortWrite { expected: usize, actual: usize },
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol(error) => write!(formatter, "{error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short output write: expected {expected} bytes, wrote {actual}"
                )
            }
            Self::Transport(error) => write!(formatter, "Cooler Master HID write failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Protocol(error) => Some(error),
            Self::Transport(error) => Some(error),
            Self::ShortWrite { .. } => None,
        }
    }
}

impl<E> From<ProtocolError> for ApplyError<E> {
    fn from(value: ProtocolError) -> Self {
        Self::Protocol(value)
    }
}

pub(crate) fn require_len(actual: usize, expected: usize) -> Result<(), ProtocolError> {
    if actual == expected {
        Ok(())
    } else {
        Err(ProtocolError::ColorCount(ColorCount { expected, actual }))
    }
}
