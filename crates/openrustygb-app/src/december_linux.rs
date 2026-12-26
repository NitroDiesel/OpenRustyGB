//! Commands for the Linux-only families added by the December upstream pin.

use std::error::Error;
use std::fmt::Write;
use std::path::Path;

use openrustygb_domain::Rgb8;
use openrustygb_driver_framework_desktop as framework;
use openrustygb_driver_retroid_ayn as retroid;

pub(super) const USAGE: &str = "  openrustygb probe-framework-desktop
  openrustygb plan-framework-desktop <RRGGBB-per-LED, 1 to 128> (prints EC commands; no device access)
  openrustygb probe-retroid-ayn
  openrustygb plan-retroid-ayn <MULTI-INDEX, for example \"blue green red\"> <RRGGBB> (no device access)
  openrustygb set-retroid-ayn --confirm-reversible-write <RRGGBB-per-discovered-LED>
  openrustygb set-retroid-ayn-brightness --confirm-reversible-write <0-to-device-maximum>";

type CommandResult = Result<(), Box<dyn Error>>;

/// Runs a matching command. Writes without the confirmation flag return `None`,
/// so the caller reports its usual unrecognized-command error.
pub(super) fn dispatch(args: &[String]) -> Option<CommandResult> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["probe-framework-desktop"] => Some(probe_framework()),
        ["plan-framework-desktop", ref colors @ ..] => {
            Some(framework_plan(colors).map(|plan| print!("{plan}")))
        }
        ["probe-retroid-ayn"] => Some(probe_retroid()),
        ["plan-retroid-ayn", order, color] => {
            Some(retroid_plan(order, color).map(|plan| println!("{plan}")))
        }
        [
            "set-retroid-ayn",
            "--confirm-reversible-write",
            ref colors @ ..,
        ] => Some(set_retroid_colors(colors)),
        [
            "set-retroid-ayn-brightness",
            "--confirm-reversible-write",
            brightness,
        ] => Some(set_retroid_brightness(brightness)),
        _ => None,
    }
}

/// Stops the fixed sysfs paths from resolving on other systems.
fn require_linux() -> CommandResult {
    if cfg!(target_os = "linux") {
        Ok(())
    } else {
        Err("this device is supported on Linux only; no path was accessed".into())
    }
}

fn parse_colors(colors: &[&str]) -> Result<Vec<Rgb8>, Box<dyn Error>> {
    colors.iter().map(|color| super::parse_rgb(color)).collect()
}

fn probe_framework() -> CommandResult {
    require_linux()?;
    let device = Path::new(framework::CROS_EC_DEVICE);
    match framework::detect_at(Path::new(framework::DMI_DIR), device)? {
        framework::Detection::OtherSystem => println!("No Framework Desktop found."),
        framework::Detection::DeviceMissing => println!(
            "Found a Framework Desktop, but {} does not exist.",
            device.display()
        ),
        framework::Detection::Found => println!(
            "Found a Framework Desktop ARGB header at {}. Lighting writes are not available.",
            device.display()
        ),
    }
    println!("Probe read DMI values only. The EC device was not opened.");
    Ok(())
}

fn framework_plan(colors: &[&str]) -> Result<String, Box<dyn Error>> {
    if colors.is_empty() || colors.len() > framework::MAX_LEDS {
        return Err(format!("expected 1 to {} colors", framework::MAX_LEDS).into());
    }
    let mut plan = String::new();
    for command in framework::color_commands(&parse_colors(colors)?) {
        write!(
            plan,
            "ioctl {:#010X}, EC command {:#06X} v{}, {} bytes:",
            framework::CROS_EC_DEV_IOCXCMD_V2,
            command.command,
            command.version,
            command.outsize
        )?;
        for byte in command.payload() {
            write!(plan, " {byte:02X}")?;
        }
        plan.push('\n');
    }
    plan.push_str("Plan only. No device was accessed.\n");
    Ok(plan)
}

fn find_retroid() -> Result<Option<retroid::RetroidAyn>, Box<dyn Error>> {
    require_linux()?;
    Ok(retroid::detect_at(
        Path::new(retroid::MODEL_PATH),
        Path::new(retroid::LEDS_CLASS),
    )?)
}

fn require_retroid() -> Result<retroid::RetroidAyn, Box<dyn Error>> {
    find_retroid()?.ok_or_else(|| "no Retroid or AYN RGB LEDs found".into())
}

fn probe_retroid() -> CommandResult {
    if let Some(device) = find_retroid()? {
        println!(
            "Found {} with {} RGB LEDs, brightness {}/{}.",
            device.model(),
            device.led_count(),
            device.brightness()?,
            device.max_brightness()?
        );
        for (path, color) in device.led_directories().zip(device.colors()?) {
            println!(
                "  {} #{:02X}{:02X}{:02X}",
                path.display(),
                color.r,
                color.g,
                color.b
            );
        }
    } else {
        println!("No Retroid or AYN RGB LEDs found.");
    }
    println!("Probe was read-only. No attribute was written.");
    Ok(())
}

fn retroid_plan(order: &str, color: &str) -> Result<String, Box<dyn Error>> {
    let payload = retroid::ChannelOrder::parse(order)?.payload(super::parse_rgb(color)?);
    Ok(format!(
        "multi_intensity: {payload}\nPlan only. No device was accessed."
    ))
}

fn set_retroid_colors(colors: &[&str]) -> CommandResult {
    let colors = parse_colors(colors)?;
    let device = require_retroid()?;
    if colors.len() != device.led_count() {
        return Err(format!(
            "expected {} colors, one per LED, got {}",
            device.led_count(),
            colors.len()
        )
        .into());
    }
    device.set_colors(0, &colors)?;
    println!("Wrote Direct colors to {} LEDs.", colors.len());
    Ok(())
}

fn set_retroid_brightness(brightness: &str) -> CommandResult {
    let brightness = brightness.parse()?;
    let device = require_retroid()?;
    device.set_brightness(brightness)?;
    println!(
        "Set {} LEDs to brightness {brightness}.",
        device.led_count()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Option<CommandResult> {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        dispatch(&args)
    }

    #[test]
    fn writes_need_the_confirmation_flag() {
        for args in [
            &["set-retroid-ayn", "FF0000"][..],
            &["set-retroid-ayn", "--confirm-persistent-write", "FF0000"],
            &["set-retroid-ayn-brightness", "10"],
            &[
                "set-framework-desktop",
                "--confirm-reversible-write",
                "FF0000",
            ],
            &["probe-retroid-ayn", "/tmp"],
            &["probe-framework-desktop", "/dev/other"],
            &[],
        ] {
            assert!(run(args).is_none(), "{args:?}");
        }
    }

    #[test]
    fn confirmed_writes_reject_bad_values_before_detection() {
        let flag = "--confirm-reversible-write";
        let error = |args: &[&str]| run(args).unwrap().unwrap_err().to_string();
        assert!(error(&["set-retroid-ayn", flag, "red"]).contains("RRGGBB"));
        assert!(error(&["set-retroid-ayn-brightness", flag, "-1"]).contains("digit"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn device_commands_refuse_other_systems() {
        let flag = "--confirm-reversible-write";
        for args in [
            &["probe-framework-desktop"][..],
            &["probe-retroid-ayn"],
            &["set-retroid-ayn", flag, "FF0000"],
            &["set-retroid-ayn-brightness", flag, "1"],
        ] {
            let error = run(args).unwrap().unwrap_err().to_string();
            assert!(error.contains("Linux only"), "{error}");
        }
    }

    #[test]
    fn framework_plan_prints_exact_commands_and_limits_colors() {
        assert_eq!(
            framework_plan(&["010203", "FF8000"]).unwrap(),
            "ioctl 0xC014EC00, EC command 0x013A v0, 8 bytes: 00 02 01 02 03 FF 80 00\n\
             Plan only. No device was accessed.\n"
        );
        assert_eq!(framework_plan(&["000000"; 65]).unwrap().lines().count(), 3);
        assert!(framework_plan(&[]).is_err());
        assert!(framework_plan(&["000000"; 129]).is_err());
        assert!(framework_plan(&["12345"]).is_err());
    }

    #[test]
    fn retroid_plan_applies_channel_order() {
        let plan = retroid_plan("blue green red", "FF0007").unwrap();
        assert!(plan.starts_with("multi_intensity: 7 0 255\n"));
        assert!(retroid_plan("red green", "FF0007").is_err());
    }
}
