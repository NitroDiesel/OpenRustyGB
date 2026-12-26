//! One direct request. A `set-cooler-master` command can match on [`DirectRequest`].

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::argb::{ARGB_PORT_COUNT, argb_reports};
use crate::desk::gd160_reports;
use crate::detect::Kind;
use crate::error::{ApplyError, ProtocolError};
use crate::gen2::{GEN2_CHANNEL_COUNT, argb_gen2_a1_reports};
use crate::gpu::gpu_direct_reports;
use crate::keyboard::{keyboard_v1_reports, keyboard_v2_reports};
use crate::monitor::monitor_reports;
use crate::mouse::{mouse_711_reports, mouse_712_reports, mouse_reports};
use crate::mousemat::mousemat_reports;
use crate::report::{REPORT_LEN, write_reports};
use crate::rgb::rgb_reports;
use crate::small_argb::small_argb_reports;

/// Direct payload. The variant is the kind a CLI command dispatches on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectRequest<'a> {
    KeyboardV1(&'a [Rgb8]),
    KeyboardV2 {
        product_id: u16,
        colors: &'a [Rgb8],
    },
    Argb {
        ports: [&'a [Rgb8]; ARGB_PORT_COUNT],
        header: Rgb8,
    },
    SmallArgb(&'a [Rgb8]),
    ArgbGen2A1 {
        channels: [&'a [Rgb8]; GEN2_CHANNEL_COUNT],
    },
    Rgb(&'a [Rgb8]),
    Mouse {
        product_id: u16,
        colors: &'a [Rgb8],
    },
    Mouse711(&'a [Rgb8]),
    Mouse712(&'a [Rgb8]),
    Mousemat(&'a [Rgb8]),
    Gpu {
        radeon_6900: bool,
        colors: &'a [Rgb8],
        brightness: u8,
    },
    Monitor(&'a [Rgb8]),
    Gd160(&'a [Rgb8]),
}

impl DirectRequest<'_> {
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::KeyboardV1(_) => Kind::KeyboardV1,
            Self::KeyboardV2 { .. } => Kind::KeyboardV2,
            Self::Argb { .. } => Kind::Argb,
            Self::SmallArgb(_) => Kind::SmallArgb,
            Self::ArgbGen2A1 { .. } => Kind::ArgbGen2A1,
            Self::Rgb(_) => Kind::Rgb,
            Self::Mouse { product_id, .. } => {
                if product_id == crate::detect::PID_MM530 {
                    Kind::Mouse530
                } else {
                    Kind::Mouse7xx
                }
            }
            Self::Mouse711(_) => Kind::Mouse711,
            Self::Mouse712(_) => Kind::Mouse712,
            Self::Mousemat(_) => Kind::Mousemat,
            Self::Gpu { radeon_6900, .. } => {
                if radeon_6900 {
                    Kind::Gpu6900
                } else {
                    Kind::Gpu6000
                }
            }
            Self::Monitor(_) => Kind::Monitor,
            Self::Gd160(_) => Kind::Gd160,
        }
    }
}

/// # Errors
///
/// Returns the kind's [`ProtocolError`] when the color count is not valid.
pub fn direct_reports(
    request: &DirectRequest<'_>,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    match *request {
        DirectRequest::KeyboardV1(colors) => keyboard_v1_reports(colors),
        DirectRequest::KeyboardV2 { product_id, colors } => keyboard_v2_reports(product_id, colors),
        DirectRequest::Argb { ports, header } => argb_reports(ports, header),
        DirectRequest::SmallArgb(colors) => small_argb_reports(colors),
        DirectRequest::ArgbGen2A1 { channels } => argb_gen2_a1_reports(channels),
        DirectRequest::Rgb(colors) => rgb_reports(colors),
        DirectRequest::Mouse { product_id, colors } => mouse_reports(product_id, colors),
        DirectRequest::Mouse711(colors) => mouse_711_reports(colors),
        DirectRequest::Mouse712(colors) => mouse_712_reports(colors),
        DirectRequest::Mousemat(colors) => mousemat_reports(colors),
        DirectRequest::Gpu {
            radeon_6900,
            colors,
            brightness,
        } => gpu_direct_reports(radeon_6900, colors, brightness),
        DirectRequest::Monitor(colors) => monitor_reports(colors),
        DirectRequest::Gd160(colors) => gd160_reports(colors),
    }
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when the payload's color
/// count is not valid for that kind.
pub fn apply_direct<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    request: &DirectRequest<'_>,
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &direct_reports(request)?)
}
