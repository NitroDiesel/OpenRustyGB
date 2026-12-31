//! Single-color controls for devices that cannot share their family's normal writer.
//! A plan only uses compiled metadata. No device is opened before consent.
use super::{hardware, parse_rgb, recognition};
use openrustygb_domain::{Rgb8, hardware::registrations};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo, LightingIo};
use openrustygb_driver_hid_lamp_array as lamp;
use openrustygb_transport_hid::{HidInventory, HidOutput, REPORT_DESCRIPTOR_MAX_LEN};
use std::error::Error;
use std::io;

#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(super) const USAGE: &str = "  openrustygb plan-lighting VID PID RRGGBB (offline)\n  openrustygb set-lighting <confirmation from plan> VID PID RRGGBB";
const SAVE: &str = "--confirm-persistent-write";
const DIRECT: &str = "--confirm-reversible-write";

struct Plan {
    rule: HidDeviceMatch,
    name: &'static str,
    consent: &'static str,
    action: &'static str,
    color: Rgb8,
}

impl Plan {
    fn new(vid: u16, pid: u16, color: Rgb8) -> Result<Self> {
        let (rule, name) = recognition::selector(vid, pid)
            .ok_or("no dedicated lighting route for this VID and PID")?;
        let ids = format!("{vid:04X}:{pid:04X}");
        let row = registrations()
            .iter()
            .find(|r| r.ids == ids && r.name == name && r.dedicated_lighting() && r.applies_here())
            .ok_or("no applicable catalog registration")?;
        let action = match (vid, pid) {
            (0x2516, _) => "Set static color in the active onboard keyboard profile",
            (0x17ef, 0x60d5) => "Set static lighting with automatic keyboard save",
            (0x04d9, 0xa1e8) => {
                "Replace the shared eight-color palette and set the active mouse profile to static"
            }
            (0x187c, 0x1020) => "Set monitor logo and power lights together",
            (0x04d9, 0x0245) => "Stop the current animation and enter live paint mode",
            (0x320f, 0x5055 | 0x50f6) => "Read keyboard capabilities and send one direct frame",
            (0x1e71, 0x3014) => "Read the fan topology and set the Kraken fan LEDs",
            (0x1e7d, 0x2e22 | 0x2f09) => "Preview for three seconds and release direct control",
            (0x0b05, 0x1ace) => {
                "Set all exposed LampArray lights without changing the receiver mode"
            }
            (0x0b05, 0x1b29) => "Send a direct frame to all four cooler LEDs",
            _ => return Err("no dedicated command".into()),
        };
        Ok(Self {
            rule,
            name,
            action,
            color,
            consent: if row.persistent_confirmation() {
                SAVE
            } else {
                DIRECT
            },
        })
    }

    fn apply(&self, io: &mut impl LightingIo) -> io::Result<()> {
        let c = self.color;
        let pid = self.rule.product_id;
        match (self.rule.vendor_id, pid) {
            (0x2516, _) => openrustygb_driver_cooler_master::v3::solid(io, pid, c),
            (0x17ef, 0x60d5) => openrustygb_driver_lenovo_usb::k500::solid(io, c),
            (0x04d9, 0xa1e8) => openrustygb_driver_holtek::v70::solid(io, c),
            (0x187c, 0x1020) => openrustygb_driver_alienware_monitor::aw3226q::direct(io, [c; 2]),
            (0x04d9, 0x0245) => openrustygb_driver_ducky_keyboard::one_series::paint(io, c),
            (0x320f, 0x5055 | 0x50f6) => {
                openrustygb_driver_evision_keyboard::compact::direct(io, pid, c)
            }
            (0x1e71, 0x3014) => openrustygb_driver_nzxt_hue2::plus::direct(io, c),
            (0x1e7d, 0x2e22) => openrustygb_driver_roccat::direct::xtd(io, c),
            (0x0b05, 0x1b29) => io.output(openrustygb_driver_asus_aura_usb::lc_iii::direct([c; 4])),
            _ => Err(io::Error::other(
                "additional interface or descriptor required",
            )),
        }
    }

    fn execute(&self) -> Result<()> {
        let endpoints = HidInventory::enumerate()?;
        let ep = unique(&endpoints, self.rule)?;
        let pair = (ep.vendor_id, ep.product_id) == (0x1e7d, 0x2f09);
        let companion = pair
            .then(|| mini_led(&endpoints, ep, self.rule))
            .transpose()?;
        let mut device = HidOutput::<65>::open_matching(ep, self.rule)?;
        match companion {
            Some((led, rule)) => {
                let mut leds = HidOutput::<65>::open_matching(led, rule)?;
                openrustygb_driver_roccat::direct::mini(&mut device, &mut leds, self.color)?;
            }
            None if (ep.vendor_id, ep.product_id) == (0x0b05, 0x1ace) => {
                let mut descriptor = [0; REPORT_DESCRIPTOR_MAX_LEN];
                let n = device.get_report_descriptor(&mut descriptor)?;
                let bytes = descriptor.get(..n).ok_or("invalid HID descriptor length")?;
                omni(&mut device, bytes, self.color)?;
            }
            None => self.apply(&mut device)?,
        }
        println!(
            "Lighting transfer completed for {}. Verify the result on the device.",
            self.name
        );
        Ok(())
    }
}

fn unique(endpoints: &[HidEndpointInfo], rule: HidDeviceMatch) -> Result<&HidEndpointInfo> {
    let mut matches = endpoints.iter().filter(|ep| rule.matches(ep));
    let ep = matches.next().ok_or("matching HID collection not found")?;
    if matches.next().is_some() {
        return Err("multiple matching HID collections, refusing to choose".into());
    }
    Ok(ep)
}

fn mini_led<'a>(
    endpoints: &'a [HidEndpointInfo],
    ctrl: &HidEndpointInfo,
    rule: HidDeviceMatch,
) -> Result<(&'a HidEndpointInfo, HidDeviceMatch)> {
    let link = openrustygb_driver_roccat::vulcan_link(rule.product_id);
    let led_rule = HidDeviceMatch {
        interface_number: Some(link.led_interface),
        usage_page: Some(link.led_page),
        usage: None,
        ..rule
    };
    let led = unique(endpoints, led_rule)?;
    // Two incomplete keyboards can each supply one of the two collections.
    // A matching firmware revision alone cannot establish a physical pair.
    if ctrl
        .serial_number
        .as_deref()
        .is_none_or(|s| s.trim().is_empty())
    {
        return Err("Vulcan II Mini requires a shared, nonempty serial number".into());
    }
    if ctrl.serial_number != led.serial_number || ctrl.release_number != led.release_number {
        return Err("Vulcan interfaces disagree about device identity".into());
    }
    Ok((led, led_rule))
}

fn omni(io: &mut impl LightingIo, descriptor: &[u8], color: Rgb8) -> io::Result<()> {
    let ids = lamp::parse_report_ids(descriptor);
    if !ids.is_complete() {
        return Err(io::Error::other("receiver LampArray is unavailable"));
    }
    let attributes = io.get::<{ lamp::ATTRIBUTES_REPORT_LEN }>(ids.lamp_array_attributes)?;
    let count = lamp::effective_lamp_count(ids, lamp::parse_lamp_array_attributes(&attributes));
    if !(1..=4096).contains(&count) {
        return Err(io::Error::other("invalid receiver lamp count"));
    }
    let frames =
        lamp::direct_update_reports(ids.lamp_multi_update, &vec![color; usize::from(count)]);
    io.feature(*lamp::control_report(ids.lamp_array_control, 0).as_bytes())?;
    for frame in frames {
        if let Err(err) = io.feature(*frame.as_bytes()) {
            let _ = io.feature(*lamp::control_report(ids.lamp_array_control, 1).as_bytes());
            return Err(err);
        }
    }
    Ok(())
}

pub(super) fn dispatch(args: &[String]) -> Option<Result<()>> {
    let (cmd, args) = args.split_first()?;
    match cmd.as_str() {
        "plan-lighting" => Some(run(args, None)),
        "set-lighting" => Some(match args.split_first() {
            Some((flag, tail)) => run(tail, Some(flag)),
            None => Err(USAGE.into()),
        }),
        _ => None,
    }
}

fn run(args: &[String], confirmation: Option<&str>) -> Result<()> {
    let [vid, pid, hex] = args else {
        return Err(USAGE.into());
    };
    let plan = Plan::new(hardware::id(vid)?, hardware::id(pid)?, parse_rgb(hex)?)?;
    match confirmation {
        None => {
            println!(
                "{} · #{hex}\n{}.\n{}\nRequired flag {}. Offline plan only.",
                plan.name,
                plan.action,
                if plan.consent == SAVE {
                    "Changes may persist. No automatic undo."
                } else {
                    "Direct lighting. The last color may remain."
                },
                plan.consent
            );
            Ok(())
        }
        Some(flag) if flag == plan.consent => plan.execute(),
        Some(_) => Err(format!("{} requires {}", plan.name, plan.consent).into()),
    }
}
