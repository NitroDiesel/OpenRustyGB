//! NVIDIA Illumination GPU lighting (native `NVIDIAIlluminationController`).
//!
//! Detection matches a PCI row, then uses NVAPI. Each zone update sends
//! `ClientIllumZonesGetControl` with version `72012` and `bDefault` clear,
//! edits that zone, then sends `ClientIllumZonesSetControl`. The native
//! accessor waits 30 ms after every call. RGBW cards that do not treat RGBW
//! as RGB collapse near-gray colors onto the white channel. This crate does
//! not call NVAPI.

#![forbid(unsafe_code)]

mod detectors;

use std::fmt;

pub use detectors::{DETECTORS, Detector};
use openrustygb_domain::Rgb8;

pub const ZONE_CONTROL_VERSION: u32 = 72_012;
pub const NVAPI_BUFFER_MS: u64 = 30;
pub const GET_CONTROL: u8 = 0;
pub const SET_CONTROL: u8 = 1;
pub const CTRL_MANUAL: u8 = 0;
pub const MAX_ZONES: usize = 32;
pub const MODE_OFF: u8 = 0;
pub const MODE_DIRECT: u8 = 1;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_DEFAULT: u8 = 100;
pub const BRIGHTNESS_MAX: u8 = 100;

/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS` (`1 << 4`).
pub const MODE_FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

pub const VENDOR: &str = "NVIDIA";
pub const DESCRIPTION: &str = "NVIDIA Illumination RGB GPU Device";
pub const LED_NAME: &str = "Entire Zone";
pub const ACTIVE_MODE: usize = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZoneType {
    Invalid = 0,
    Rgb = 1,
    Fixed = 2,
    Rgbw = 3,
    Single = 4,
}

impl ZoneType {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rgb" => Some(Self::Rgb),
            "fixed" => Some(Self::Fixed),
            "rgbw" => Some(Self::Rgbw),
            "single" => Some(Self::Single),
            _ => None,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Rgbw => "RGBW",
            Self::Fixed => "FIXED COLOR",
            Self::Single => "SINGLE COLOR",
            Self::Invalid => "",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Zone {
    pub kind: ZoneType,
    pub ctrl_mode: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub w: u8,
    pub brightness: u8,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            kind: ZoneType::Invalid,
            ctrl_mode: 0,
            r: 0,
            g: 0,
            b: 0,
            w: 0,
            brightness: 0,
        }
    }
}

impl Zone {
    #[must_use]
    pub const fn new(kind: ZoneType) -> Self {
        Self {
            kind,
            ctrl_mode: 0,
            r: 0,
            g: 0,
            b: 0,
            w: 0,
            brightness: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Control {
    pub version: u32,
    pub default_params: bool,
    pub zone_count: u32,
    pub zones: [Zone; MAX_ZONES],
}

impl Default for Control {
    fn default() -> Self {
        Self::query_template()
    }
}

impl Control {
    #[must_use]
    pub const fn query_template() -> Self {
        Self {
            version: ZONE_CONTROL_VERSION,
            default_params: false,
            zone_count: 0,
            zones: [Zone::new(ZoneType::Invalid); MAX_ZONES],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

impl Detector {
    #[must_use]
    pub const fn matches(self, ids: PciIds) -> bool {
        self.vendor == ids.vendor
            && self.device == ids.device
            && self.subsystem_vendor == ids.subsystem_vendor
            && self.subsystem_device == ids.subsystem_device
    }

    #[must_use]
    pub const fn ids(self) -> PciIds {
        PciIds {
            vendor: self.vendor,
            device: self.device,
            subsystem_vendor: self.subsystem_vendor,
            subsystem_device: self.subsystem_device,
        }
    }
}

#[must_use]
pub fn matching_detectors(ids: PciIds) -> Vec<&'static Detector> {
    DETECTORS.iter().filter(|row| row.matches(ids)).collect()
}

#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    DETECTORS.iter().find(|row| row.matches(ids))
}

#[must_use]
pub fn zone_name(index: u8, kind: ZoneType) -> String {
    format!("{index} - {}", kind.label())
}

/// Native `getZoneColor` reads the RGB manual view of the zone union.
#[must_use]
pub fn zone_color(zone: &Zone) -> Rgb8 {
    match zone.kind {
        ZoneType::Single | ZoneType::Fixed => Rgb8::new(zone.brightness, 0, 0),
        _ => Rgb8::new(zone.r, zone.g, zone.b),
    }
}

#[must_use]
pub fn all_zero(red: u8, green: u8, blue: u8, white: u8) -> bool {
    [red, green, blue, white] == [0, 0, 0, 0]
}

/// RGBW white-channel collapse. The comparison is the native sequence of
/// ternaries, and the average is integer division.
#[must_use]
pub fn rgbw_channels(color: Rgb8, treats_rgbw_as_rgb: bool) -> (u8, u8, u8, u8) {
    if treats_rgbw_as_rgb {
        return (color.r, color.g, color.b, 0);
    }
    let mut min_value = 0xFF;
    let mut max_value = 0;
    min_value = if color.r < 0xFF { color.r } else { min_value };
    min_value = if color.g < min_value {
        color.g
    } else {
        min_value
    };
    min_value = if color.b < min_value {
        color.b
    } else {
        min_value
    };
    max_value = if color.r > 0 { color.r } else { max_value };
    max_value = if color.g > max_value {
        color.g
    } else {
        max_value
    };
    max_value = if color.b > max_value {
        color.b
    } else {
        max_value
    };
    if i32::from(max_value) - i32::from(min_value) <= 10 {
        let white = u8::midpoint(max_value, min_value);
        (0, 0, 0, white)
    } else {
        (color.r, color.g, color.b, 0)
    }
}

pub fn write_zone(
    zone: &mut Zone,
    mode: u8,
    color: Rgb8,
    brightness: u8,
    treats_rgbw_as_rgb: bool,
) {
    match mode {
        MODE_OFF => {
            zone.ctrl_mode = CTRL_MANUAL;
            match zone.kind {
                ZoneType::Rgb => {
                    zone.r = 0;
                    zone.g = 0;
                    zone.b = 0;
                    zone.brightness = 0;
                }
                ZoneType::Rgbw => {
                    zone.r = 0;
                    zone.g = 0;
                    zone.b = 0;
                    zone.w = 0;
                    zone.brightness = 0;
                }
                ZoneType::Single | ZoneType::Fixed => zone.brightness = 0,
                ZoneType::Invalid => {}
            }
        }
        MODE_DIRECT => {
            zone.ctrl_mode = CTRL_MANUAL;
            match zone.kind {
                ZoneType::Rgb => {
                    zone.r = color.r;
                    zone.g = color.g;
                    zone.b = color.b;
                    zone.brightness = brightness;
                }
                ZoneType::Rgbw => {
                    let (red, green, blue, white) = rgbw_channels(color, treats_rgbw_as_rgb);
                    zone.r = red;
                    zone.g = green;
                    zone.b = blue;
                    zone.w = white;
                    zone.brightness = brightness;
                }
                ZoneType::Single | ZoneType::Fixed => {
                    zone.brightness = if all_zero(color.r, color.g, color.b, 0) {
                        0
                    } else {
                        brightness
                    };
                }
                ZoneType::Invalid => {}
            }
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    Zone(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zone(zone) => {
                write!(
                    formatter,
                    "NVIDIA Illumination zone {zone} is outside 0 through 31"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

#[derive(Debug)]
pub enum ApplyError<E> {
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(formatter, "NVIDIA Illumination NVAPI call failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ApplyError<E> {}

pub trait IllumApi {
    type Error;

    /// # Errors
    ///
    /// Returns the NVAPI status when the zone-control call fails. Native still
    /// continues after a failed get.
    fn zone_control(&mut self, call: u8, control: &mut Control) -> Result<(), Self::Error>;
}

/// One `setZone` call: get, then edit `zone` if it is inside the 32-slot array,
/// then set. A failed get still attempts the set.
///
/// # Errors
///
/// Returns [`PrepareError::Zone`] before either call when `zone` is 32 or
/// above, or the first NVAPI error after both calls have been attempted.
pub fn set_zone<B: IllumApi>(
    bus: &mut B,
    control: &mut Control,
    zone: usize,
    mode: u8,
    color: Rgb8,
    brightness: u8,
    treats_rgbw_as_rgb: bool,
) -> Result<(), ApplyError<B::Error>> {
    if zone >= MAX_ZONES {
        return Err(ApplyError::Prepare(PrepareError::Zone(zone)));
    }
    *control = Control::query_template();
    let mut failure = bus.zone_control(GET_CONTROL, control).err();
    write_zone(
        &mut control.zones[zone],
        mode,
        color,
        brightness,
        treats_rgbw_as_rgb,
    );
    if let Err(error) = bus.zone_control(SET_CONTROL, control)
        && failure.is_none()
    {
        failure = Some(error);
    }
    match failure {
        Some(error) => Err(ApplyError::Bus(error)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, ApplyError, BRIGHTNESS_DEFAULT, BRIGHTNESS_MAX, CTRL_MANUAL, Control,
        DESCRIPTION, DETECTORS, Detector, GET_CONTROL, IllumApi, LED_NAME, MAX_ZONES, MODE_DIRECT,
        MODE_FLAG_HAS_BRIGHTNESS, MODE_FLAG_HAS_PER_LED_COLOR, MODE_OFF, PrepareError, SET_CONTROL,
        VENDOR, ZONE_CONTROL_VERSION, Zone, ZoneType, match_detector, rgbw_channels, set_zone,
        write_zone, zone_color, zone_name,
    };
    use openrustygb_domain::Rgb8;

    struct Bus {
        calls: Vec<u8>,
        get_ok: bool,
        fill: Control,
    }

    impl IllumApi for Bus {
        type Error = &'static str;

        fn zone_control(&mut self, call: u8, control: &mut Control) -> Result<(), Self::Error> {
            self.calls.push(call);
            if call == GET_CONTROL {
                if self.get_ok {
                    let version = control.version;
                    let default_params = control.default_params;
                    *control = self.fill.clone();
                    control.version = version;
                    control.default_params = default_params;
                    Ok(())
                } else {
                    Err("nack")
                }
            } else {
                Ok(())
            }
        }
    }

    fn filled(kind: ZoneType) -> Control {
        let mut control = Control::query_template();
        control.zone_count = 1;
        control.zones[0] = Zone::new(kind);
        control.zones[0].r = 9;
        control
    }

    #[test]
    fn direct_rgbw_collapse_and_off_zero_follow_native_rules() {
        let color = Rgb8::new(100, 105, 110);
        assert_eq!(rgbw_channels(color, false), (0, 0, 0, 105));
        assert_eq!(
            rgbw_channels(Rgb8::new(100, 111, 100), false),
            (100, 111, 100, 0)
        );
        assert_eq!(rgbw_channels(color, true), (100, 105, 110, 0));
        assert_eq!(
            rgbw_channels(Rgb8::new(255, 255, 255), false),
            (0, 0, 0, 255)
        );

        let mut zone = Zone::new(ZoneType::Rgb);
        write_zone(
            &mut zone,
            MODE_DIRECT,
            Rgb8::new(0x11, 0x22, 0x33),
            255,
            false,
        );
        assert_eq!(zone.ctrl_mode, CTRL_MANUAL);
        assert_eq!(
            (zone.r, zone.g, zone.b, zone.brightness),
            (0x11, 0x22, 0x33, 255)
        );
        assert_eq!(zone_color(&zone), Rgb8::new(0x11, 0x22, 0x33));

        let mut rgbw = Zone::new(ZoneType::Rgbw);
        write_zone(&mut rgbw, MODE_DIRECT, color, 36, false);
        assert_eq!(
            (rgbw.r, rgbw.g, rgbw.b, rgbw.w, rgbw.brightness),
            (0, 0, 0, 105, 36)
        );
        write_zone(&mut rgbw, MODE_DIRECT, color, 36, true);
        assert_eq!((rgbw.r, rgbw.g, rgbw.b, rgbw.w), (100, 105, 110, 0));

        let mut single = Zone::new(ZoneType::Single);
        write_zone(&mut single, MODE_DIRECT, Rgb8::BLACK, 100, false);
        assert_eq!(single.brightness, 0);
        write_zone(&mut single, MODE_DIRECT, Rgb8::new(1, 0, 0), 80, false);
        assert_eq!(single.brightness, 80);
        assert_eq!(zone_color(&single), Rgb8::new(80, 0, 0));

        let mut fixed = Zone::new(ZoneType::Fixed);
        write_zone(&mut fixed, MODE_OFF, color, 100, false);
        assert_eq!(fixed.brightness, 0);
        assert_eq!(fixed.ctrl_mode, CTRL_MANUAL);

        let mut invalid = Zone::new(ZoneType::Invalid);
        invalid.r = 4;
        write_zone(&mut invalid, MODE_DIRECT, color, 10, false);
        assert_eq!(invalid.ctrl_mode, CTRL_MANUAL);
        assert_eq!(invalid.r, 4);

        let mut untouched = Zone::new(ZoneType::Rgb);
        untouched.r = 7;
        write_zone(&mut untouched, 9, color, 10, false);
        assert_eq!(untouched.r, 7);
        assert_eq!(untouched.ctrl_mode, 0);

        assert_eq!(zone_name(0, ZoneType::Rgbw), "0 - RGBW");
        assert_eq!(zone_name(1, ZoneType::Single), "1 - SINGLE COLOR");
        assert_eq!(LED_NAME, "Entire Zone");
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(BRIGHTNESS_DEFAULT, 100);
        assert_eq!(BRIGHTNESS_MAX, 100);
        assert_eq!(
            MODE_FLAG_HAS_BRIGHTNESS | MODE_FLAG_HAS_PER_LED_COLOR,
            (1 << 4) | (1 << 5)
        );
        assert_eq!(VENDOR, "NVIDIA");
        assert_eq!(DESCRIPTION, "NVIDIA Illumination RGB GPU Device");
    }

    #[test]
    fn set_zone_gets_then_sets_and_a_failed_get_still_sets() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let mut bus = Bus {
            calls: Vec::new(),
            get_ok: true,
            fill: filled(ZoneType::Rgb),
        };
        let mut control = Control::default();
        set_zone(&mut bus, &mut control, 0, MODE_DIRECT, color, 255, false).unwrap();
        assert_eq!(bus.calls, vec![GET_CONTROL, SET_CONTROL]);
        assert_eq!(control.version, ZONE_CONTROL_VERSION);
        assert!(!control.default_params);
        assert_eq!(control.zones[0].r, 0x11);
        assert_eq!(control.zones[0].brightness, 255);

        let mut failed = Bus {
            calls: Vec::new(),
            get_ok: false,
            fill: filled(ZoneType::Rgb),
        };
        let mut blank = Control::default();
        assert!(matches!(
            set_zone(&mut failed, &mut blank, 0, MODE_OFF, color, 100, false).unwrap_err(),
            ApplyError::Bus("nack")
        ));
        assert_eq!(failed.calls, vec![GET_CONTROL, SET_CONTROL]);
        assert_eq!(blank.zones[0].kind, ZoneType::Invalid);
        assert_eq!(blank.zones[0].ctrl_mode, CTRL_MANUAL);
        assert_eq!(blank.zones[0].r, 0);

        let mut skipped = Bus {
            calls: Vec::new(),
            get_ok: true,
            fill: filled(ZoneType::Rgb),
        };
        assert!(matches!(
            set_zone(
                &mut skipped,
                &mut Control::default(),
                MAX_ZONES,
                MODE_OFF,
                color,
                0,
                false
            )
            .unwrap_err(),
            ApplyError::Prepare(PrepareError::Zone(MAX_ZONES))
        ));
        assert!(skipped.calls.is_empty());

        let mut kept = Bus {
            calls: Vec::new(),
            get_ok: true,
            fill: filled(ZoneType::Rgb),
        };
        let mut control = Control::default();
        set_zone(&mut kept, &mut control, 0, 9, color, 10, false).unwrap();
        assert_eq!(control.zones[0].r, 9);
        assert_eq!(control.zones[0].ctrl_mode, 0);
    }

    #[test]
    fn matcher_uses_the_pci_table_and_the_rgbw_flag() {
        assert_eq!(DETECTORS.len(), 37);
        assert!(DETECTORS.iter().all(|row| row.vendor == 0x10DE));
        let palit = match_detector(
            Detector {
                name: "",
                vendor: 0x10DE,
                device: 0x1E89,
                subsystem_vendor: 0x10DE,
                subsystem_device: 0x1E89,
                treats_rgbw_as_rgb: false,
            }
            .ids(),
        )
        .unwrap();
        assert_eq!(palit.name, "Palit GeForce RTX 2060");
        assert!(!palit.treats_rgbw_as_rgb);
        let gainward = match_detector(super::PciIds {
            vendor: 0x10DE,
            device: 0x2507,
            subsystem_vendor: 0x10DE,
            subsystem_device: 0x2507,
        })
        .unwrap();
        assert_eq!(gainward.name, "Gainward GeForce RTX 3050 LHR");
        assert!(gainward.treats_rgbw_as_rgb);
        let last = DETECTORS.last().unwrap();
        assert_eq!(last.name, "NVIDIA GeForce RTX 5090 FE");
        assert_eq!(last.device, 0x2B85);
        assert_eq!(last.subsystem_device, 0x2057);
        assert!(
            match_detector(super::PciIds {
                vendor: 0x10DE,
                device: 0x0001,
                subsystem_vendor: 0x10DE,
                subsystem_device: 0x0001,
            })
            .is_none()
        );
        assert!(ZoneType::from_name("piecewise").is_none());
    }
}
