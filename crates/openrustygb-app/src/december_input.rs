//! CLI for the input devices added by the December upstream pin.

use std::error::Error;
use std::time::{Duration, Instant};

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};
use openrustygb_driver_marsback_m1::{self as m1, Backlight, Effect, MarsbackM1, Underglow, Zone};
use openrustygb_driver_msi_clutch::{
    self as clutch, ColorEffect, Direction, EffectColor, Lighting, ModeTransaction, MotionEffect,
};
use openrustygb_driver_turtle_beach_kp7::{self as kp7, DirectFrame};
use openrustygb_transport_hid::{HidInventory, HidOutput};

use super::parse_rgb;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const PERSISTENT: &str = "--confirm-persistent-write";
const REVERSIBLE: &str = "--confirm-reversible-write";
const PREVIEW: Duration = Duration::from_secs(3);

pub(super) const USAGE: &str = "  openrustygb probe-msi-clutch-gm11
  openrustygb set-msi-clutch-gm11 --confirm-persistent-write off
  openrustygb set-msi-clutch-gm11 --confirm-persistent-write static <brightness-0-255> <RRGGBB>
  openrustygb set-msi-clutch-gm11 --confirm-persistent-write <breathing|reactive> <brightness-0-255> <speed-1-3> <RRGGBB|random>
    Breathing and reactive use one of seven firmware colors. The mouse saves every change.
  openrustygb set-msi-clutch-gm11 --confirm-persistent-write <wave|radar|horizon|ripple> <brightness-0-255> <speed-1-3> <up|down>
  openrustygb probe-marsback-m1
  openrustygb set-marsback-m1-direct --confirm-persistent-write <brightness-0-255> <RRGGBB | 87 RRGGBB colors>
  openrustygb set-marsback-m1-backlight --confirm-persistent-write <brightness-0-255> static <RRGGBB>
  openrustygb set-marsback-m1-backlight --confirm-persistent-write <brightness-0-255> breathing <speed> <RRGGBB>
  openrustygb set-marsback-m1-backlight --confirm-persistent-write <brightness-0-255> <gradient|stream|star|roll|ripple|wind> <speed>
  openrustygb set-marsback-m1-underglow --confirm-persistent-write off
  openrustygb set-marsback-m1-underglow --confirm-persistent-write <brightness-0-255> static <RRGGBB>
  openrustygb set-marsback-m1-underglow --confirm-persistent-write <brightness-0-255> <breathing|blink> <speed> <RRGGBB>
  openrustygb set-marsback-m1-underglow --confirm-persistent-write <brightness-0-255> <gradient|stream|star> <speed>
  openrustygb save-marsback-m1 --confirm-persistent-write
  openrustygb probe-turtle-beach-kp7
  openrustygb preview-turtle-beach-kp7 --confirm-reversible-write <RRGGBB | 33 RRGGBB colors> (3 seconds)";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Device {
    Clutch,
    M1,
    Kp7,
}

impl Device {
    const fn name(self) -> &'static str {
        match self {
            Self::Clutch => "MSI Clutch GM11",
            Self::M1 => m1::DETECTOR_NAME,
            Self::Kp7 => kp7::DETECTOR_NAME,
        }
    }

    fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Clutch => clutch::MATCH.into(),
            Self::M1 => m1::MATCH,
            Self::Kp7 => kp7::MATCH,
        }
    }
}

/// A fully checked command. Parsing never touches a device.
#[derive(Debug, PartialEq)]
enum Command {
    Probe(Device),
    Clutch(Lighting),
    M1Direct {
        brightness: u8,
        keys: Box<[Rgb8; m1::KEY_COUNT]>,
        underglow: Rgb8,
    },
    M1Backlight {
        effect: Effect,
        brightness: u8,
    },
    M1Underglow(Underglow),
    M1Save,
    Kp7Preview(Box<[Rgb8; kp7::LED_COUNT]>),
}

/// Runs a command owned by this module, or returns `None` for any other.
pub(super) fn dispatch(args: &[String]) -> Option<Result<()>> {
    Some(parse(args)?.and_then(run))
}

fn parse(args: &[String]) -> Option<Result<Command>> {
    let (command, rest) = args.split_first()?;
    let probe = |device| no_more(rest, Command::Probe(device));
    Some(match command.as_str() {
        "probe-msi-clutch-gm11" => probe(Device::Clutch),
        "probe-marsback-m1" => probe(Device::M1),
        "probe-turtle-beach-kp7" => probe(Device::Kp7),
        "set-msi-clutch-gm11" => confirmed(rest, PERSISTENT).and_then(parse_clutch),
        "set-marsback-m1-direct" => confirmed(rest, PERSISTENT).and_then(parse_m1_direct),
        "set-marsback-m1-backlight" => confirmed(rest, PERSISTENT).and_then(parse_m1_backlight),
        "set-marsback-m1-underglow" => confirmed(rest, PERSISTENT).and_then(parse_m1_underglow),
        "save-marsback-m1" => {
            confirmed(rest, PERSISTENT).and_then(|rest| no_more(rest, Command::M1Save))
        }
        "preview-turtle-beach-kp7" => confirmed(rest, REVERSIBLE)
            .and_then(|colors| parse_colors(colors).map(Command::Kp7Preview)),
        _ => return None,
    })
}

fn wrong_arguments() -> Box<dyn Error> {
    "wrong arguments; run openrustygb --help for usage".into()
}

fn no_more(rest: &[String], command: Command) -> Result<Command> {
    if rest.is_empty() {
        Ok(command)
    } else {
        Err(wrong_arguments())
    }
}

fn confirmed<'a>(rest: &'a [String], flag: &str) -> Result<&'a [String]> {
    match rest {
        [first, rest @ ..] if first == flag => Ok(rest),
        _ => Err(format!("this command changes the device and requires {flag}").into()),
    }
}

fn parse_brightness(input: &str) -> Result<u8> {
    input
        .parse()
        .map_err(|_| "brightness must be from 0 to 255".into())
}

/// Accepts one color for every LED or exactly one color per LED.
fn parse_colors<const N: usize>(inputs: &[String]) -> Result<Box<[Rgb8; N]>> {
    if let [color] = inputs {
        return Ok(Box::new([parse_rgb(color)?; N]));
    }
    let colors = inputs
        .iter()
        .map(|input| parse_rgb(input))
        .collect::<Result<Vec<_>>>()?;
    colors
        .try_into()
        .map_err(|_| format!("expected 1 or {N} RRGGBB colors").into())
}

fn parse_clutch_speed(input: &str) -> Result<u8> {
    input
        .parse()
        .ok()
        .filter(|speed| (clutch::SPEED_MIN..=clutch::SPEED_MAX).contains(speed))
        .ok_or_else(|| "speed must be from 1 to 3".into())
}

fn parse_clutch_color(input: &str) -> Result<EffectColor> {
    if input == "random" {
        return Ok(EffectColor::Random);
    }
    match parse_rgb(input)? {
        // The protocol has no black and would show red instead.
        Rgb8::BLACK => Err("this effect cannot show black; use off instead".into()),
        color => Ok(EffectColor::Nearest(color)),
    }
}

fn parse_clutch(args: &[String]) -> Result<Command> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let lighting = match args[..] {
        ["off"] => Lighting::Off,
        ["static", brightness, color] => Lighting::Static {
            color: parse_rgb(color)?,
            brightness: parse_brightness(brightness)?,
        },
        [mode @ ("breathing" | "reactive"), brightness, speed, color] => Lighting::Color {
            effect: if mode == "breathing" {
                ColorEffect::Breathing
            } else {
                ColorEffect::Reactive
            },
            color: parse_clutch_color(color)?,
            speed: parse_clutch_speed(speed)?,
            brightness: parse_brightness(brightness)?,
        },
        [mode, brightness, speed, direction] => Lighting::Motion {
            effect: match mode {
                "wave" => MotionEffect::Wave,
                "radar" => MotionEffect::Radar,
                "horizon" => MotionEffect::Horizon,
                "ripple" => MotionEffect::Ripple,
                _ => return Err(wrong_arguments()),
            },
            direction: match direction {
                "up" => Direction::Up,
                "down" => Direction::Down,
                _ => return Err("direction must be up or down".into()),
            },
            speed: parse_clutch_speed(speed)?,
            brightness: parse_brightness(brightness)?,
        },
        _ => return Err(wrong_arguments()),
    };
    Ok(Command::Clutch(lighting))
}

fn parse_m1_direct(args: &[String]) -> Result<Command> {
    let [brightness, colors @ ..] = args else {
        return Err(wrong_arguments());
    };
    let leds: Box<[Rgb8; m1::LED_COUNT]> = parse_colors(colors)?;
    Ok(Command::M1Direct {
        brightness: parse_brightness(brightness)?,
        keys: Box::new(std::array::from_fn(|index| leds[index])),
        underglow: leds[m1::KEY_COUNT],
    })
}

/// Reads `EFFECT [SPEED] [RRGGBB]`, where the effect decides what is required.
fn parse_effect(zone: Zone, args: &[String]) -> Result<Effect> {
    let [name, parameters @ ..] = args else {
        return Err(wrong_arguments());
    };
    let spec = zone
        .effects()
        .iter()
        .find(|spec| spec.name.eq_ignore_ascii_case(name))
        .ok_or(m1::InvalidEffect::UnknownName)?;
    let (speed, color) = match (spec.speed.is_some(), spec.takes_color, parameters) {
        (true, true, [speed, color]) => (Some(speed), Some(color)),
        (true, false, [speed]) => (Some(speed), None),
        (false, true, [color]) => (None, Some(color)),
        _ => return Err(wrong_arguments()),
    };
    let speed = speed
        .map(|speed| speed.parse())
        .transpose()
        .map_err(|_| "speed must be a whole number")?;
    let color = color.map(|color| parse_rgb(color)).transpose()?;
    Ok(Effect::new(zone, name, speed, color)?)
}

fn parse_m1_backlight(args: &[String]) -> Result<Command> {
    let [brightness, effect @ ..] = args else {
        return Err(wrong_arguments());
    };
    Ok(Command::M1Backlight {
        effect: parse_effect(Zone::Backlight, effect)?,
        brightness: parse_brightness(brightness)?,
    })
}

fn parse_m1_underglow(args: &[String]) -> Result<Command> {
    let underglow = match args {
        [mode] if mode == "off" => Underglow::Off,
        // Upstream shows a fixed underglow color through its direct mode.
        [brightness, mode, color] if mode == "static" => Underglow::Direct {
            color: parse_rgb(color)?,
            brightness: parse_brightness(brightness)?,
        },
        [brightness, effect @ ..] => Underglow::Effect {
            effect: parse_effect(Zone::Underglow, effect)?,
            brightness: parse_brightness(brightness)?,
        },
        [] => return Err(wrong_arguments()),
    };
    Ok(Command::M1Underglow(underglow))
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Probe(device) => return probe(device),
        Command::Clutch(lighting) => {
            let mut output = open::<{ clutch::PALETTE_REPORT_LEN }>(Device::Clutch)?;
            ModeTransaction::new(lighting).apply(&mut output)?;
            println!("Sent one MSI Clutch GM11 mode. The mouse saves mode changes by itself.");
            return Ok(());
        }
        Command::M1Direct {
            brightness,
            keys,
            underglow,
        } => open_m1()?.set_device(
            &Backlight::Direct {
                keys: &keys,
                brightness,
            },
            &Underglow::Direct {
                color: underglow,
                brightness,
            },
        )?,
        Command::M1Backlight { effect, brightness } => {
            open_m1()?.set_backlight(&Backlight::Effect { effect, brightness })?;
        }
        Command::M1Underglow(underglow) => open_m1()?.set_underglow(&underglow)?,
        Command::M1Save => {
            open_m1()?.save()?;
            println!("Marsback M1 confirmed that it saved its current lighting.");
            return Ok(());
        }
        Command::Kp7Preview(colors) => return preview_kp7(&colors),
    }
    println!("Sent the Marsback M1 lighting change without a save command.");
    Ok(())
}

fn preview_kp7(colors: &[Rgb8; kp7::LED_COUNT]) -> Result<()> {
    let frame = DirectFrame::new(colors);
    let mut output = open::<{ kp7::OUTPUT_REPORT_LEN }>(Device::Kp7)?;
    let deadline = Instant::now() + PREVIEW;
    let frames = frame.hold(&mut output, |interval| {
        if Instant::now() + interval >= deadline {
            return false;
        }
        std::thread::sleep(interval);
        true
    })?;
    println!(
        "Sent {frames} Turtle Beach KP7 frames. The keypad should return to its onboard effect."
    );
    Ok(())
}

fn open_m1() -> Result<MarsbackM1<HidOutput<{ m1::REPORT_LEN }>>> {
    Ok(MarsbackM1::new(open(Device::M1)?))
}

fn open<const N: usize>(device: Device) -> Result<HidOutput<N>> {
    let endpoints = HidInventory::enumerate()?;
    let endpoint = unique_endpoint(&endpoints, device)?;
    Ok(HidOutput::open_matching(endpoint, device.matcher())?)
}

/// Some platforms list one device node once per usage. Different paths are ambiguous.
fn unique_endpoint(endpoints: &[HidEndpointInfo], device: Device) -> Result<&HidEndpointInfo> {
    let mut exact = endpoints
        .iter()
        .filter(|endpoint| device.matcher().matches(endpoint));
    let first = exact
        .next()
        .ok_or_else(|| format!("no exact {} lighting endpoint found", device.name()))?;
    if exact.any(|endpoint| endpoint.path_bytes() != first.path_bytes()) {
        return Err(format!(
            "more than one {} endpoint found; refusing to choose",
            device.name()
        )
        .into());
    }
    Ok(first)
}

fn probe(device: Device) -> Result<()> {
    let endpoints = HidInventory::enumerate()?;
    let mut found = false;
    for endpoint in endpoints
        .iter()
        .filter(|endpoint| device.matcher().matches(endpoint))
    {
        found = true;
        println!(
            "Found {} endpoint: {:04X}:{:04X}, interface {}, usage {:04X}:{:04X}",
            device.name(),
            endpoint.vendor_id,
            endpoint.product_id,
            endpoint.interface_number,
            endpoint.usage_page,
            endpoint.usage
        );
    }
    if !found {
        println!("No exact {} lighting endpoint found.", device.name());
    }
    println!("Probe completed without opening a report session or writing a report.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn parsed(line: &str) -> Result<Command> {
        parse(&args(line)).expect("command belongs to this module")
    }

    #[test]
    fn other_commands_are_left_alone() {
        assert!(parse(&[]).is_none());
        assert!(parse(&args("probe-msi-vigor-gk30")).is_none());
    }

    #[test]
    fn probes_need_no_confirmation_and_take_no_arguments() {
        for (name, device) in [
            ("probe-msi-clutch-gm11", Device::Clutch),
            ("probe-marsback-m1", Device::M1),
            ("probe-turtle-beach-kp7", Device::Kp7),
        ] {
            assert_eq!(parsed(name).unwrap(), Command::Probe(device));
            assert!(parsed(&format!("{name} extra")).is_err());
        }
    }

    #[test]
    fn writes_need_their_exact_confirmation() {
        for (command, values, flag, wrong) in [
            ("set-msi-clutch-gm11", "off", PERSISTENT, REVERSIBLE),
            (
                "set-marsback-m1-direct",
                "255 FF0000",
                PERSISTENT,
                REVERSIBLE,
            ),
            (
                "set-marsback-m1-backlight",
                "255 static FF0000",
                PERSISTENT,
                REVERSIBLE,
            ),
            ("set-marsback-m1-underglow", "off", PERSISTENT, REVERSIBLE),
            ("save-marsback-m1", "", PERSISTENT, REVERSIBLE),
            ("preview-turtle-beach-kp7", "FF0000", REVERSIBLE, PERSISTENT),
        ] {
            assert!(
                parsed(&format!("{command} {flag} {values}")).is_ok(),
                "{command}"
            );
            for bad in ["", wrong] {
                let error = parsed(&format!("{command} {bad} {values}")).unwrap_err();
                assert!(error.to_string().contains(flag), "{command}");
            }
        }
    }

    #[test]
    fn clutch_modes_are_validated() {
        let parse = |line: &str| parsed(&format!("set-msi-clutch-gm11 {PERSISTENT} {line}"));
        assert_eq!(
            parse("static 128 010203").unwrap(),
            Command::Clutch(Lighting::Static {
                color: Rgb8::new(1, 2, 3),
                brightness: 128
            })
        );
        assert_eq!(
            parse("reactive 1 3 random").unwrap(),
            Command::Clutch(Lighting::Color {
                effect: ColorEffect::Reactive,
                color: EffectColor::Random,
                speed: 3,
                brightness: 1
            })
        );
        assert_eq!(
            parse("horizon 1 2 down").unwrap(),
            Command::Clutch(Lighting::Motion {
                effect: MotionEffect::Horizon,
                direction: Direction::Down,
                speed: 2,
                brightness: 1
            })
        );
        for bad in [
            "",
            "off 1",
            "static 256 010203",
            "breathing 1 0 FF0000",
            "breathing 1 4 FF0000",
            "breathing 1 1 000000",
            "wave 1 1 left",
            "unknown 1 1 up",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn marsback_commands_are_validated() {
        let parse = |command: &str, values: &str| {
            parsed(&format!("set-marsback-m1-{command} {PERSISTENT} {values}"))
        };
        let direct = |count| parse("direct", &format!("9 {}", vec!["010203"; count].join(" ")));
        assert!(direct(1).is_ok());
        assert!(direct(m1::LED_COUNT).is_ok());
        for bad in [0, m1::LED_COUNT - 1, m1::LED_COUNT + 1] {
            assert!(direct(bad).is_err());
        }
        assert!(parse("backlight", "9 wind 5000").is_ok());
        assert!(parse("backlight", "9 breathing 6000 FF0000").is_ok());
        assert!(parse("underglow", "9 blink 5 FF0000").is_ok());
        assert_eq!(
            parse("underglow", "9 static 010203").unwrap(),
            Command::M1Underglow(Underglow::Direct {
                color: Rgb8::new(1, 2, 3),
                brightness: 9
            })
        );
        for (zone, bad) in [
            ("backlight", "9 wind"),
            ("backlight", "9 wind 5000 FF0000"),
            ("backlight", "9 wind 9000"),
            ("backlight", "9 static"),
            ("backlight", "9 off"),
            ("underglow", "9 wind 5000"),
            ("underglow", "9 blink 11 FF0000"),
            ("underglow", "9 off"),
        ] {
            assert!(parse(zone, bad).is_err(), "{zone} {bad}");
        }
    }

    #[test]
    fn parse_errors_do_not_repeat_arguments() {
        let error = parsed(&format!("set-msi-clutch-gm11 {PERSISTENT} secret")).unwrap_err();
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn endpoint_selection_refuses_distinct_paths_only() {
        let endpoint = |path: &str, usage| {
            HidEndpointInfo::new(
                Arc::from(path.as_bytes()),
                0x31D6,
                0x006E,
                2,
                1,
                usage,
                None,
                None,
                None,
            )
        };
        assert!(unique_endpoint(&[], Device::M1).is_err());
        let same = [endpoint("a", 1), endpoint("a", 2)];
        assert_eq!(unique_endpoint(&same, Device::M1).unwrap(), &same[0]);
        let distinct = [endpoint("a", 1), endpoint("b", 1)];
        assert!(unique_endpoint(&distinct, Device::M1).is_err());
        assert!(unique_endpoint(&same, Device::Kp7).is_err());
    }
}
