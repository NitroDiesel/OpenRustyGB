//! Offline commands for the two MS-7B78 families added in December 2026.
//!
//! Every value comes from the command line. No command reads DMI or PCI data,
//! enters Super I/O or opens an `SMBus`.

use std::error::Error;
use std::time::Duration;

use openrustygb_domain::Rgb8;
use openrustygb_driver_msi_function_led_superio as function_led;
use openrustygb_driver_msi_mystic_light_smbus as mystic_light;

use mystic_light::{AnalogZone, BusIdentity, DigitalMode, Effect, GlobalMode, JRainbowMode, Step};

pub(super) const USAGE: &str = "  \
  openrustygb identify-msi-function-led <DMI board name> <chip ID>
  openrustygb plan-msi-function-led <steady|off|breathing> <current LDN> <current mode register>
  openrustygb identify-msi-mystic-light <DMI board name> <PCI vendor> <PCI device> <subsystem vendor> <subsystem device> <board ID> <signature>
  openrustygb plan-msi-mystic-light direct RRGGBB [seven more RRGGBB]
  openrustygb plan-msi-mystic-light <off|breathing|flashing|double-flashing|marquee|meteor|stack|rainbow|lightning|default> [RRGGBB]
  openrustygb plan-msi-mystic-light-zone <io-cover|mystic-light-1|mystic-light-2|mystic-light-3|mystic-light-4|logo-1|logo-2|jrgb1> <direct|off|breathing|flashing|double-flashing|lightning> [RRGGBB]
  openrustygb plan-msi-jrainbow <off|static|rainbow-wave|color-ring|planetary|double-meteor|energy|adagio|blink|clock|color-pulse|color-shift|color-wave|marquee|rainbow|visor> [RRGGBB]";

const FUNCTION_LED_NOTE: &str =
    "Offline result only; DMI was not read and Super I/O was not entered.";
const MYSTIC_LIGHT_NOTE: &str =
    "Offline result only; DMI and PCI data were not read and no SMBus was opened.";

/// Runs one of this module's commands, or returns `None` for any other one.
pub(super) fn dispatch(args: &[String]) -> Option<Result<(), Box<dyn Error>>> {
    let text = report(args)?;
    Some(text.map(|text| println!("{text}")))
}

fn report(args: &[String]) -> Option<Result<String, Box<dyn Error>>> {
    let (command, rest) = args.split_first()?;
    Some(match command.as_str() {
        "identify-msi-function-led" => identify_function_led(rest),
        "plan-msi-function-led" => plan_function_led(rest),
        "identify-msi-mystic-light" => identify_mystic_light(rest),
        "plan-msi-mystic-light" => plan_mystic_light(rest),
        "plan-msi-mystic-light-zone" => plan_mystic_light_zone(rest),
        "plan-msi-jrainbow" => plan_jrainbow(rest),
        _ => return None,
    })
}

fn identify_function_led(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [mainboard, chip_id] = args else {
        return Err("MSI function LED identity needs a DMI board name and a chip ID".into());
    };
    let chip_id = parse_hex(chip_id, 4)?;
    let board = function_led::match_board(mainboard)
        .filter(|board| function_led::chip_matches(board, chip_id));
    let result = board.map_or_else(
        || "No MSI function LED match.".to_owned(),
        |board| {
            format!(
                "Match: {} at {}.",
                board.name,
                function_led::location(board.sio_port)
            )
        },
    );
    Ok(format!("{result}\n{FUNCTION_LED_NOTE}"))
}

fn plan_function_led(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [mode, logical_device, mode_register] = args else {
        return Err(
            "MSI function LED plan needs a mode, the current LDN and the mode register".into(),
        );
    };
    let mode = function_led::Mode::parse(mode)
        .ok_or("MSI function LED mode must be steady, off or breathing")?;
    let before = function_led::Snapshot {
        logical_device: parse_hex_byte(logical_device)?,
        mode_register: parse_hex_byte(mode_register)?,
    };
    let mut lines = vec![format!("MSI function LED {} plan:", mode.name())];
    lines.extend(function_led::plan_mode(mode, before).into_iter().map(
        |operation| match operation {
            function_led::Operation::Enter => "enter".to_owned(),
            function_led::Operation::Read { register, value } => {
                format!("read 0x{:02X}, assume 0x{value:02X}", register.index())
            }
            function_led::Operation::Write { register, value } => {
                format!("write 0x{:02X} = 0x{value:02X}", register.index())
            }
        },
    ));
    lines.push(FUNCTION_LED_NOTE.to_owned());
    Ok(lines.join("\n"))
}

fn identify_mystic_light(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [
        mainboard,
        vendor,
        device,
        subsystem_vendor,
        subsystem_device,
        board_id,
        signature,
    ] = args
    else {
        return Err(
            "MSI Mystic Light identity needs a DMI board name, four PCI IDs, a board ID and a signature"
                .into(),
        );
    };
    let bus = BusIdentity {
        vendor: parse_hex(vendor, 4)?,
        device: parse_hex(device, 4)?,
        subsystem_vendor: parse_hex(subsystem_vendor, 4)?,
        subsystem_device: parse_hex(subsystem_device, 4)?,
    };
    let board_id = parse_hex_byte(board_id)?;
    let signature = parse_hex_byte(signature)?;
    let result = if mystic_light::match_host(mainboard, bus)
        && mystic_light::identity_matches(board_id, signature)
    {
        format!(
            "Match: {} at SMBus address 0x{:02X}.",
            mystic_light::NAME,
            mystic_light::ADDRESS
        )
    } else {
        "No MSI Mystic Light SMBus match.".to_owned()
    };
    Ok(format!("{result}\n{MYSTIC_LIGHT_NOTE}"))
}

fn plan_mystic_light(args: &[String]) -> Result<String, Box<dyn Error>> {
    let (effect, colors) = args
        .split_first()
        .ok_or("MSI Mystic Light plan needs an effect")?;
    let effect = parse_effect(effect)?;
    let (mode, zone_colors) = if effect == Effect::Direct {
        (GlobalMode::DIRECT, parse_zone_colors(colors)?)
    } else {
        let mode = GlobalMode::new(effect, parse_optional_color(colors)?)?;
        (mode, [Rgb8::BLACK; mystic_light::ANALOG_ZONE_COUNT])
    };
    let steps = mystic_light::plan_mode(mode, zone_colors);
    Ok(render_steps(effect.name(), &steps))
}

fn plan_mystic_light_zone(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [zone, effect, color @ ..] = args else {
        return Err("MSI Mystic Light zone plan needs a zone and an effect".into());
    };
    let zone = AnalogZone::parse(zone)
        .ok_or_else(|| format!("unknown MSI Mystic Light analog zone: {zone}"))?;
    let effect = parse_effect(effect)?;
    let mode = mystic_light::ZoneMode::new(effect, parse_optional_color(color)?)?;
    let steps = mystic_light::plan_zone_mode(zone, mode);
    Ok(render_steps(
        &format!("{} {}", zone.name(), effect.name()),
        &steps,
    ))
}

fn plan_jrainbow(args: &[String]) -> Result<String, Box<dyn Error>> {
    let (token, color) = args
        .split_first()
        .ok_or("MSI JRAINBOW1 plan needs a mode")?;
    let mode =
        JRainbowMode::parse(token).ok_or_else(|| format!("unknown MSI JRAINBOW1 mode: {token}"))?;
    let setting = DigitalMode::new(mode, parse_optional_color(color)?)?;
    let steps = mystic_light::plan_digital_mode(setting);
    Ok(render_steps(
        &format!("{} {}", mystic_light::JRAINBOW_ZONE_NAME, mode.name()),
        &steps,
    ))
}

fn render_steps(title: &str, steps: &[Step]) -> String {
    let wait: Duration = steps
        .iter()
        .map(|step| match step {
            Step::Write { .. } => Duration::ZERO,
            Step::Delay(duration) => *duration,
        })
        .sum();
    let writes = steps
        .iter()
        .filter(|step| matches!(step, Step::Write { .. }))
        .count();
    let mut lines = vec![format!(
        "MSI Mystic Light {title} plan for a new controller at address 0x{:02X}: {writes} writes, {} ms of delays:",
        mystic_light::ADDRESS,
        wait.as_millis()
    )];
    lines.extend(steps.iter().map(|step| match step {
        Step::Write { register, value } => {
            format!("write 0x{:02X} = 0x{value:02X}", register.address())
        }
        Step::Delay(duration) => format!("wait {} ms", duration.as_millis()),
    }));
    lines.push(MYSTIC_LIGHT_NOTE.to_owned());
    lines.join("\n")
}

fn parse_effect(token: &str) -> Result<Effect, Box<dyn Error>> {
    Effect::parse(token).ok_or_else(|| format!("unknown MSI Mystic Light effect: {token}").into())
}

fn parse_optional_color(colors: &[String]) -> Result<Option<Rgb8>, Box<dyn Error>> {
    match colors {
        [] => Ok(None),
        [color] => super::parse_rgb(color).map(Some),
        _ => Err("this MSI lighting plan takes at most one color".into()),
    }
}

/// One color fills every zone. Otherwise each zone needs its own.
fn parse_zone_colors(
    colors: &[String],
) -> Result<[Rgb8; mystic_light::ANALOG_ZONE_COUNT], Box<dyn Error>> {
    if let [color] = colors {
        return Ok([super::parse_rgb(color)?; mystic_light::ANALOG_ZONE_COUNT]);
    }
    let colors = colors
        .iter()
        .map(|color| super::parse_rgb(color))
        .collect::<Result<Vec<_>, _>>()?;
    colors.try_into().map_err(|colors: Vec<Rgb8>| {
        format!(
            "MSI Mystic Light Direct needs 1 or {} colors, got {}",
            mystic_light::ANALOG_ZONE_COUNT,
            colors.len()
        )
        .into()
    })
}

/// Hexadecimal with an optional `0x` prefix and at most `digits` digits.
fn parse_hex(text: &str, digits: usize) -> Result<u16, Box<dyn Error>> {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if hex.is_empty() || hex.len() > digits || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("{text:?} must be 1 to {digits} hexadecimal digits").into());
    }
    Ok(u16::from_str_radix(hex, 16)?)
}

fn parse_hex_byte(text: &str) -> Result<u8, Box<dyn Error>> {
    Ok(u8::try_from(parse_hex(text, 2)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAINBOARD: &str = "X470 GAMING PRO CARBON (MS-7B78)";

    fn run(args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        report(&args)
            .expect("known command")
            .map_err(|error| error.to_string())
    }

    #[test]
    fn other_commands_are_left_to_the_application() {
        assert!(dispatch(&[]).is_none());
        for command in ["probe-msi-rgb", "set-msi-function-led", "plan-msi"] {
            assert!(dispatch(&[command.to_owned()]).is_none());
        }
    }

    #[test]
    fn usage_lists_every_command() {
        for line in USAGE.lines() {
            assert!(line.starts_with("  openrustygb "), "{line:?}");
            let command = line.split_whitespace().nth(1).expect("command").to_owned();
            assert!(report(&[command]).is_some_and(|result| result.is_err()));
        }
        assert_eq!(USAGE.lines().count(), 7);
    }

    #[test]
    fn identities_need_every_native_match_value() {
        let matched = run(&["identify-msi-function-led", MAINBOARD, "0xD352"]).expect("identity");
        assert!(matched.contains(
            "Match: MSI X470 Gaming Pro Carbon Function LED at Super-IO: 0x4E, LDN 0x12."
        ));
        assert!(matched.ends_with(FUNCTION_LED_NOTE));
        for (board, chip) in [(MAINBOARD, "D450"), ("MS-7B78", "D350")] {
            let result = run(&["identify-msi-function-led", board, chip]).expect("identity");
            assert!(result.starts_with("No MSI function LED match."));
        }

        let identity = |device, signature| {
            run(&[
                "identify-msi-mystic-light",
                MAINBOARD,
                "1022",
                device,
                "1462",
                "7B78",
                "78",
                signature,
            ])
            .expect("identity")
        };
        assert!(identity("790B", "0A").starts_with("Match: MSI X470 Gaming Pro Carbon at"));
        assert!(identity("790B", "0B").starts_with("No MSI Mystic Light SMBus match."));
        assert!(identity("790E", "0A").starts_with("No MSI Mystic Light SMBus match."));
    }

    #[test]
    fn function_led_plan_restores_the_logical_device() {
        let plan = run(&["plan-msi-function-led", "breathing", "0B", "A1"]).expect("plan");
        let lines: Vec<_> = plan.lines().collect();
        assert_eq!(lines[1], "enter");
        assert!(lines.contains(&"write 0xE4 = 0xA9"));
        assert_eq!(lines[lines.len() - 2], "write 0x07 = 0x0B");
        assert_eq!(lines[lines.len() - 1], FUNCTION_LED_NOTE);
    }

    #[test]
    fn mystic_light_plans_report_writes_and_delays() {
        // Preparation is 34 writes with 8 waits; Direct adds 7 writes per zone.
        for args in [
            vec!["plan-msi-mystic-light", "direct", "112233"],
            [vec!["plan-msi-mystic-light", "direct"], vec!["112233"; 8]].concat(),
        ] {
            let plan = run(&args).expect("direct");
            assert!(plan.contains("90 writes, 240 ms of delays"), "{plan}");
            assert!(plan.ends_with(MYSTIC_LIGHT_NOTE));
        }
        let zone = run(&["plan-msi-mystic-light-zone", "io-cover", "off"]).expect("zone");
        assert!(zone.contains("I/O Cover Off plan"));
        assert!(zone.contains("write 0x81 = 0x04"));
        let digital = run(&["plan-msi-jrainbow", "off"]).expect("digital");
        assert!(digital.contains("JRAINBOW1 Off plan"));
        assert!(digital.contains("14 writes, 180 ms of delays"), "{digital}");
    }

    #[test]
    fn invalid_arguments_are_rejected() {
        for args in [
            vec!["identify-msi-function-led", MAINBOARD],
            vec!["identify-msi-function-led", MAINBOARD, "1D350"],
            vec!["identify-msi-function-led", MAINBOARD, "+350"],
            vec!["plan-msi-function-led", "1", "0B", "A1"],
            vec!["plan-msi-function-led", "off", "100", "A1"],
            vec!["plan-msi-function-led", "off", "0B", ""],
            vec!["plan-msi-mystic-light", "0x90", "112233"],
            vec!["plan-msi-mystic-light", "breathing"],
            vec!["plan-msi-mystic-light", "rainbow", "112233"],
            vec!["plan-msi-mystic-light", "direct"],
            vec!["plan-msi-mystic-light", "direct", "112233", "112233"],
            vec!["plan-msi-mystic-light", "breathing", "11223"],
            vec!["plan-msi-mystic-light-zone", "jrainbow1", "off"],
            vec!["plan-msi-mystic-light-zone", "jrgb1", "rainbow"],
            vec!["plan-msi-jrainbow", "energy"],
            vec!["plan-msi-jrainbow", "static", "112233", "445566"],
        ] {
            assert!(run(&args).is_err(), "{args:?}");
        }
    }
}
