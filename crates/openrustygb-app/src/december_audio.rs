//! Guarded commands for the Corsair Void, Fractal Design Scape and Klipsch
//! `ProMedia` Lumina drivers.

use std::error::Error;
use std::time::{Duration, Instant};

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{HidEndpointInfo, OutputReport, OutputWriter, send_feature};
use openrustygb_driver_corsair_void as void;
use openrustygb_driver_fractal_design as scape;
use openrustygb_driver_klipsch_lumina as lumina;
use openrustygb_transport_hid::{HidInventory, HidOutput, HidTransportError};

use super::parse_rgb;

pub(super) const USAGE: &str = "  openrustygb probe-corsair-void
  openrustygb preview-corsair-void --confirm-reversible-write <LEFT-RRGGBB> <RIGHT-RRGGBB>
    Holds the colors for three seconds, then returns lighting to the headset.
  openrustygb probe-fractal-scape
  openrustygb preview-fractal-scape --confirm-persistent-write <RRGGBB | 12-RRGGBB-colors>
    Streams for three seconds. The headset stays on effect slot 1 afterward.
  openrustygb set-fractal-scape-custom --confirm-persistent-write <RRGGBB | 12-RRGGBB-colors>
    Overwrites effect slot 1 and selects it.
  openrustygb set-fractal-scape-off --confirm-persistent-write
  openrustygb probe-klipsch-lumina
  openrustygb set-klipsch-lumina --confirm-persistent-write direct <brightness-0-100|keep> <RRGGBB | 12-RRGGBB-colors>
  openrustygb set-klipsch-lumina --confirm-persistent-write <static|breathing> <brightness-0-100|keep> RRGGBB
  openrustygb set-klipsch-lumina --confirm-persistent-write <rainbow|aurora-cool|aurora-warm|music-react|music-react-blue-purple|music-react-cyan-blue|music-react-red-pink|music-react-yellow-orange> <brightness-0-100|keep>
  openrustygb set-klipsch-lumina --confirm-persistent-write off
    Unavailable on Windows, where the HID backend cannot read the speaker state.";

const REVERSIBLE: &str = "--confirm-reversible-write";
const PERSISTENT: &str = "--confirm-persistent-write";
const PREVIEW_SECONDS: u32 = 3;
const TICK: Duration = Duration::from_secs(1);

type CommandResult = Result<(), Box<dyn Error>>;

/// Runs a command owned by this module. Returns `None` for any other command.
pub(super) fn dispatch(args: &[String]) -> Option<CommandResult> {
    let (command, rest) = args.split_first()?;
    let result = match command.as_str() {
        "probe-corsair-void" => no_arguments(rest).and_then(|()| probe_void()),
        "probe-fractal-scape" => no_arguments(rest).and_then(|()| probe_scape()),
        "probe-klipsch-lumina" => no_arguments(rest).and_then(|()| probe_lumina()),
        "preview-corsair-void" => confirmed(rest, REVERSIBLE).and_then(set_void),
        "preview-fractal-scape" => confirmed(rest, PERSISTENT).and_then(stream_scape),
        "set-fractal-scape-custom" => confirmed(rest, PERSISTENT)
            .and_then(led_colors)
            .and_then(|colors| store_scape(&scape::StoredUpdate::custom(&colors), "Custom")),
        "set-fractal-scape-off" => confirmed(rest, PERSISTENT)
            .and_then(no_arguments)
            .and_then(|()| store_scape(&scape::StoredUpdate::off(), "Off")),
        "set-klipsch-lumina" => confirmed(rest, PERSISTENT).and_then(set_lumina),
        _ => return None,
    };
    Some(result)
}

fn no_arguments(args: &[String]) -> CommandResult {
    if args.is_empty() {
        Ok(())
    } else {
        Err("this command takes no further arguments".into())
    }
}

fn confirmed<'a>(args: &'a [String], flag: &str) -> Result<&'a [String], Box<dyn Error>> {
    match args.split_first() {
        Some((confirmation, rest)) if confirmation == flag => Ok(rest),
        _ => Err(format!("refusing to write without {flag} as the first argument").into()),
    }
}

/// Accepts one color for every LED or exactly twelve colors.
fn led_colors(args: &[String]) -> Result<[Rgb8; 12], Box<dyn Error>> {
    let colors = args
        .iter()
        .map(|value| parse_rgb(value))
        .collect::<Result<Vec<_>, _>>()?;
    if let [color] = colors.as_slice() {
        return Ok([*color; 12]);
    }
    colors
        .try_into()
        .map_err(|colors: Vec<_>| format!("expected 1 or 12 colors, got {}", colors.len()).into())
}

/// Selects one endpoint and refuses to choose between different paths. Some
/// platforms list one path several times, once per HID usage.
fn unique<'a>(
    endpoints: &'a [HidEndpointInfo],
    matches: impl Fn(&HidEndpointInfo) -> bool,
    label: &str,
) -> Result<&'a HidEndpointInfo, Box<dyn Error>> {
    let mut found = endpoints.iter().filter(|endpoint| matches(endpoint));
    let endpoint = found
        .next()
        .ok_or_else(|| format!("no {label} endpoint found"))?;
    if found.any(|other| other.path_bytes() != endpoint.path_bytes()) {
        return Err(format!("more than one {label} endpoint found; refusing to choose").into());
    }
    Ok(endpoint)
}

fn print_probe(
    label: &str,
    name: impl Fn(&HidEndpointInfo) -> Option<&'static str>,
) -> CommandResult {
    let mut found = false;
    for endpoint in HidInventory::enumerate()? {
        if let Some(name) = name(&endpoint) {
            found = true;
            println!(
                "Found {name} {:04X}:{:04X} interface {} usage {:04X}:{:04X}",
                endpoint.vendor_id,
                endpoint.product_id,
                endpoint.interface_number,
                endpoint.usage_page,
                endpoint.usage
            );
        }
    }
    if !found {
        println!("No {label} lighting endpoint found.");
    }
    println!(
        "Probe completed by HID enumeration only; no device was opened and no report was written."
    );
    Ok(())
}

fn probe_void() -> CommandResult {
    print_probe("Corsair Void Pro", |endpoint| {
        void::matcher(endpoint).and_then(|matched| void::device_name(matched.product_id))
    })
}

fn probe_scape() -> CommandResult {
    print_probe("Fractal Design Scape", |endpoint| {
        scape::matcher(endpoint).and_then(|matched| scape::device_name(matched.product_id))
    })
}

fn probe_lumina() -> CommandResult {
    print_probe("Klipsch ProMedia Lumina", |endpoint| {
        lumina::matches(endpoint).then_some("Klipsch ProMedia Lumina")
    })
}

fn set_void(args: &[String]) -> CommandResult {
    let [left, right] = args else {
        return Err("Corsair Void needs a left and a right color".into());
    };
    let (left, right) = (parse_rgb(left)?, parse_rgb(right)?);
    let endpoints = HidInventory::enumerate()?;
    let endpoint = unique(
        &endpoints,
        |endpoint| void::matcher(endpoint).is_some(),
        "Corsair Void Pro lighting",
    )?;
    let matcher = void::matcher(endpoint).ok_or("Corsair Void matcher missing after match")?;
    let mut output = HidOutput::<{ void::REGISTER_REPORT_LEN }>::open_matching(endpoint, matcher)?;
    hold_void(&mut output, left, right, std::thread::sleep)?;
    println!(
        "Sent a {PREVIEW_SECONDS}-second Corsair Void preview and returned lighting to the headset. Visible colors are unverified."
    );
    Ok(())
}

fn hold_void<W: void::VoidOutput>(
    output: &mut W,
    left: Rgb8,
    right: Rgb8,
    mut sleep: impl FnMut(Duration),
) -> Result<(), void::VoidError<W::IoError>> {
    let mut lighting = void::HostLighting::new(output);
    for _ in 0..PREVIEW_SECONDS {
        lighting.set_colors(left, right, Instant::now())?;
        sleep(TICK);
    }
    lighting.release()
}

type ScapeDevice = HidOutput<{ scape::REPORT_LEN }>;

fn open_scape() -> Result<ScapeDevice, Box<dyn Error>> {
    let endpoints = HidInventory::enumerate()?;
    let endpoint = unique(
        &endpoints,
        |endpoint| scape::matcher(endpoint).is_some(),
        "Fractal Design Scape lighting",
    )?;
    let matcher = scape::matcher(endpoint).ok_or("Scape matcher missing after match")?;
    Ok(HidOutput::open_matching(endpoint, matcher)?)
}

fn stream_scape(args: &[String]) -> CommandResult {
    let colors = led_colors(args)?;
    hold_scape(&mut open_scape()?, &colors, std::thread::sleep)?;
    println!(
        "Sent a {PREVIEW_SECONDS}-second Fractal Design Scape Direct preview and stopped the stream. The headset remains on effect slot 1."
    );
    Ok(())
}

fn hold_scape<IO: scape::ScapeIo>(
    io: &mut IO,
    colors: &[Rgb8; scape::LED_COUNT],
    mut sleep: impl FnMut(Duration),
) -> Result<(), scape::ScapeError<IO::IoError>> {
    let mut stream = scape::DirectStream::start(io, colors, Instant::now())?;
    for _ in 0..PREVIEW_SECONDS {
        sleep(TICK);
        stream.keep_alive(Instant::now())?;
    }
    stream.stop()
}

fn store_scape(update: &scape::StoredUpdate, mode: &str) -> CommandResult {
    update.apply(&mut open_scape()?)?;
    println!("Applied one explicitly confirmed persistent Fractal Design Scape {mode} update.");
    Ok(())
}

struct LuminaDevice {
    vendor: HidOutput<{ lumina::REPORT_LEN }>,
    lamp_array: Option<HidOutput<{ lumina::LAMP_ARRAY_CONTROL_LEN }>>,
}

impl lumina::LuminaIo for LuminaDevice {
    type Error = HidTransportError;

    fn write_report(&mut self, report: &[u8; lumina::REPORT_LEN]) -> Result<usize, Self::Error> {
        self.vendor.write_output(&OutputReport::from_array(*report))
    }

    fn get_input_report(
        &mut self,
        report: &mut [u8; lumina::REPORT_LEN],
    ) -> Result<usize, Self::Error> {
        self.vendor.get_input_report(report)
    }

    fn send_lamp_array_control(
        &mut self,
        report: &[u8; lumina::LAMP_ARRAY_CONTROL_LEN],
    ) -> Result<bool, Self::Error> {
        let Some(device) = &mut self.lamp_array else {
            return Ok(false);
        };
        send_feature(device, &OutputReport::from_array(*report))?;
        Ok(true)
    }
}

fn parse_lumina(args: &[String]) -> Result<(lumina::Lighting, Option<u8>), Box<dyn Error>> {
    let (mode, rest) = args.split_first().ok_or("Klipsch Lumina needs a mode")?;
    if mode == "off" {
        no_arguments(rest)?;
        return Ok((lumina::Lighting::Off, None));
    }
    let (brightness, colors) = rest
        .split_first()
        .ok_or("Klipsch Lumina needs a brightness from 0 to 100, or keep")?;
    let brightness = if brightness == "keep" {
        None
    } else {
        Some(
            brightness
                .parse()
                .ok()
                .filter(|value| *value <= lumina::BRIGHTNESS_MAX)
                .ok_or("Klipsch Lumina brightness must be 0 to 100, or keep")?,
        )
    };
    let one_color = || match colors {
        [color] => parse_rgb(color),
        _ => Err("this Klipsch Lumina mode needs exactly one color".into()),
    };
    let lighting = match mode.as_str() {
        "direct" => lumina::Lighting::Direct(led_colors(colors)?),
        "static" => lumina::Lighting::Static(one_color()?),
        "breathing" => lumina::Lighting::Breathing(one_color()?),
        _ => {
            no_arguments(colors)?;
            if mode == "rainbow" {
                lumina::Lighting::Rainbow
            } else {
                lumina::PRESETS
                    .iter()
                    .find(|preset| preset.name.to_ascii_lowercase().replace(' ', "-") == *mode)
                    .map(lumina::Lighting::Preset)
                    .ok_or_else(|| format!("unknown Klipsch Lumina mode {mode}"))?
            }
        }
    };
    Ok((lighting, brightness))
}

fn set_lumina(args: &[String]) -> CommandResult {
    let (lighting, brightness) = parse_lumina(args)?;
    // The driver must read the speaker state before it changes anything.
    HidOutput::<{ lumina::REPORT_LEN }>::require_input_report_support()?;
    let endpoints = HidInventory::enumerate()?;
    let vendor = unique(
        &endpoints,
        lumina::matches,
        "Klipsch ProMedia Lumina vendor",
    )?;
    // Direct renders nothing until the LampArray interface is unlocked, so stop
    // here instead of leaving the speakers dark.
    let lamp_array = if matches!(lighting, lumina::Lighting::Direct(_)) {
        let endpoint = unique(
            &endpoints,
            |endpoint| lumina::LAMP_ARRAY_MATCH.matches(endpoint),
            "Klipsch ProMedia Lumina LampArray",
        )?;
        if endpoint.serial_number != vendor.serial_number {
            return Err("the Klipsch Lumina interfaces report different serial numbers".into());
        }
        Some(HidOutput::open_matching(
            endpoint,
            lumina::LAMP_ARRAY_MATCH,
        )?)
    } else {
        None
    };
    let device = LuminaDevice {
        vendor: HidOutput::open_matching(vendor, lumina::VENDOR_MATCH)?,
        lamp_array,
    };
    let mut speakers = lumina::Lumina::connect(device, lumina::SystemClock)?;
    speakers.apply(&lighting, brightness)?;
    println!(
        "Applied one explicitly confirmed persistent Klipsch ProMedia Lumina update (firmware {}).",
        speakers.state().firmware
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use openrustygb_driver_api::{PendingInputReader, TimedInputReader};

    use super::*;

    fn arguments(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    /// Only for commands that must fail before HID enumeration.
    fn refusal(line: &str) -> String {
        dispatch(&arguments(line))
            .expect("command belongs to this module")
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn other_commands_are_left_to_the_caller() {
        assert!(dispatch(&[]).is_none());
        assert!(dispatch(&arguments("set-corsair-hydro 112233")).is_none());
    }

    #[test]
    fn writes_need_the_right_confirmation() {
        for (command, flag, wrong) in [
            ("preview-corsair-void", REVERSIBLE, PERSISTENT),
            ("preview-fractal-scape", PERSISTENT, REVERSIBLE),
            ("set-fractal-scape-custom", PERSISTENT, REVERSIBLE),
            ("set-fractal-scape-off", PERSISTENT, REVERSIBLE),
            ("set-klipsch-lumina", PERSISTENT, REVERSIBLE),
        ] {
            for line in [
                command.to_owned(),
                format!("{command} {wrong} 112233 112233"),
                format!("{command} 112233 {flag}"),
            ] {
                assert!(refusal(&line).contains(flag), "{line}");
            }
        }
    }

    #[test]
    fn invalid_arguments_fail_before_enumeration() {
        for line in [
            "probe-corsair-void extra",
            "preview-corsair-void --confirm-reversible-write 112233",
            "preview-corsair-void --confirm-reversible-write 112233 zz2233",
            "preview-fractal-scape --confirm-persistent-write",
            "set-fractal-scape-custom --confirm-persistent-write 112233 112233",
            "set-fractal-scape-off --confirm-persistent-write 112233",
            "set-klipsch-lumina --confirm-persistent-write",
            "set-klipsch-lumina --confirm-persistent-write off 50",
            "set-klipsch-lumina --confirm-persistent-write rainbow",
            "set-klipsch-lumina --confirm-persistent-write rainbow 101",
            "set-klipsch-lumina --confirm-persistent-write rainbow 50 112233",
            "set-klipsch-lumina --confirm-persistent-write static keep",
            "set-klipsch-lumina --confirm-persistent-write direct 50 112233 112233",
            "set-klipsch-lumina --confirm-persistent-write aurora 50",
        ] {
            let message = refusal(line);
            assert!(!message.contains("endpoint"), "{line}: {message}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn lumina_refuses_on_windows_before_enumeration() {
        let message = refusal("set-klipsch-lumina --confirm-persistent-write rainbow keep");
        assert!(message.contains("input control transfers"), "{message}");
    }

    #[test]
    fn lumina_modes_parse_to_native_requests() {
        let parse = |line: &str| parse_lumina(&arguments(line)).unwrap();
        assert_eq!(parse("off"), (lumina::Lighting::Off, None));
        assert_eq!(parse("rainbow 0"), (lumina::Lighting::Rainbow, Some(0)));
        assert_eq!(
            parse("static keep 010203"),
            (lumina::Lighting::Static(Rgb8::new(1, 2, 3)), None)
        );
        for preset in &lumina::PRESETS {
            let name = preset.name.to_ascii_lowercase().replace(' ', "-");
            assert!(USAGE.contains(&name));
            assert_eq!(
                parse(&format!("{name} 100")),
                (lumina::Lighting::Preset(preset), Some(100))
            );
        }
    }

    #[test]
    fn selection_refuses_two_devices_but_allows_one_path_listed_twice() {
        let endpoint = |path: &[u8], usage| {
            HidEndpointInfo::new(
                Arc::from(path),
                0x18B5,
                0x0070,
                4,
                0xFF00,
                usage,
                None,
                None,
                None,
            )
        };
        let same = [endpoint(b"a", 1), endpoint(b"a", 2)];
        assert!(unique(&same, lumina::matches, "test").is_ok());
        let different = [endpoint(b"a", 1), endpoint(b"b", 1)];
        assert!(unique(&different, lumina::matches, "test").is_err());
        assert!(unique(&[], lumina::matches, "test").is_err());
    }

    /// Records reports and acknowledges the latest one.
    #[derive(Default)]
    struct Recorder(Vec<Vec<u8>>);

    impl<const N: usize> OutputWriter<N> for Recorder {
        type Error = io::Error;

        fn write_output(&mut self, report: &OutputReport<N>) -> io::Result<usize> {
            self.0.push(report.as_bytes().to_vec());
            Ok(N)
        }
    }

    impl<const N: usize> PendingInputReader<N> for Recorder {
        type Error = io::Error;

        fn read_pending(&mut self, _: &mut [u8; N]) -> io::Result<usize> {
            Ok(0)
        }
    }

    impl<const N: usize> TimedInputReader<N> for Recorder {
        type Error = io::Error;

        fn read_input_timeout(&mut self, report: &mut [u8; N], _: i32) -> io::Result<usize> {
            let last = self.0.last().expect("a command was sent");
            report[..3].copy_from_slice(&last[..3]);
            Ok(N)
        }
    }

    #[test]
    fn previews_are_bounded_and_end_by_giving_lighting_back() {
        let color = Rgb8::new(1, 2, 3);
        let mut held = Duration::ZERO;
        let mut output = Recorder::default();
        hold_void(&mut output, color, color, |time| held += time).unwrap();
        assert_eq!(held, Duration::from_secs(3));
        assert_eq!(output.0.first().unwrap(), &[0xC8, 1, 0]);
        assert_eq!(output.0.last().unwrap(), &[0xC8, 0, 0]);

        held = Duration::ZERO;
        let mut output = Recorder::default();
        hold_scape(&mut output, &[color; 12], |time| held += time).unwrap();
        assert_eq!(held, Duration::from_secs(3));
        assert_eq!(output.0.last().unwrap()[..3], [2, 0xA5, 0xF1]);
    }
}
