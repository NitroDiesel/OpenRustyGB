//! Extract the registration vocabulary used in the December tree. This is a
//! pinned data importer, not a C++ preprocessor. Unknown tokens fail the check.
use super::{PORTED_FAMILIES, UPSTREAM_COMMIT, compare_reference, repository_root};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Symbols = BTreeMap<String, BTreeSet<String>>;
const CATALOG: &str = "crates/openrustygb-domain/src/hardware.tsv";
const DIGEST: &str = "2ab57b16e5b76f43aa2ff9f86935b62868c871ea7306bb51a05096232ed7cc18";

/// CI uses the reviewed data without relying on an upstream checkout.
pub(super) fn verify(root: &Path) -> Result<()> {
    let text = fs::read_to_string(root.join(CATALOG))?.replace("\r\n", "\n");
    let mut digest = String::with_capacity(64);
    for byte in Sha256::digest(text.as_bytes()) {
        write!(digest, "{byte:02x}")?;
    }
    if digest != DIGEST || !text.starts_with(&format!("# OpenRGB {UPSTREAM_COMMIT} ")) {
        return Err("registration catalog changed. Compare against the pinned source before updating its digest".into());
    }
    let mut owners = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut count = 0;
    for line in text.lines().skip(2) {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [name, _, _, _, driver, _] = fields.as_slice() else {
            return Err("bad registration row".into());
        };
        names.insert(*name);
        owners.insert(*driver);
        count += 1;
    }
    let expected = PORTED_FAMILIES
        .iter()
        .filter(|(family, _)| *family != "CorsairController")
        .map(|(_, driver)| *driver)
        .collect::<BTreeSet<_>>();
    if owners != expected {
        return Err("catalog owner set differs from controller inventory".into());
    }
    println!(
        "Pinned registrations: {count} ({} distinct labels, {} driver owners)",
        names.len(),
        owners.len()
    );
    Ok(())
}

fn files(root: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for item in fs::read_dir(root)? {
        let entry = item?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files(&path, out)?;
        } else if entry.file_type()?.is_file()
            && matches!(path.extension().and_then(|s| s.to_str()), Some("cpp" | "h"))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn uncomment(src: &str) -> String {
    let mut out = String::new();
    let mut chars = src.chars().peekable();
    let mut string = false;
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('/', Some('/')) if !string => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
                out.push('\n');
            }
            ('/', Some('*')) if !string => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '*' && chars.next_if_eq(&'/').is_some() {
                        break;
                    }
                    if next == '\n' {
                        out.push('\n');
                    }
                }
                out.push(' ');
            }
            ('\\', Some(_)) if string => {
                out.push(c);
                out.extend(chars.next());
            }
            ('"', _) => {
                string = !string;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn define(symbols: &mut Symbols, text: &str) {
    for line in text.lines().map(str::trim) {
        let pair = if let Some(rest) = line
            .strip_prefix("#define")
            .filter(|s| s.starts_with(char::is_whitespace))
        {
            rest.trim().split_once(char::is_whitespace)
        } else {
            line.split_once('=').filter(|(key, _)| {
                !key.trim().is_empty()
                    && key
                        .trim()
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            })
        };
        if let Some((key, value)) = pair {
            let value = value.trim().trim_end_matches([',', ';']);
            if number(value).is_some() || value.starts_with('"') {
                symbols
                    .entry(key.trim().into())
                    .or_default()
                    .insert(value.into());
            }
        }
    }
}

fn number(text: &str) -> Option<u16> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).ok()
    } else {
        text.parse().ok()
    }
}

fn resolve<'a>(symbols: &'a Symbols, key: &'a str) -> Result<&'a str> {
    if number(key).is_some() || key.starts_with('"') {
        return Ok(key);
    }
    let values = symbols
        .get(key)
        .ok_or_else(|| format!("unknown constant {key}"))?;
    if values.len() != 1 {
        return Err(format!("ambiguous {key}: {values:?}").into());
    }
    Ok(values.first().unwrap())
}

fn rows(line: &str, symbols: &Symbols, driver: &str) -> Result<Vec<String>> {
    let (kind, args) = line.split_once('(').ok_or("missing arguments")?;
    let kind = kind.trim();
    if matches!(
        kind,
        "REGISTER_CUSTOM_UDEV_RULE"
            | "REGISTER_PRE_DETECTION_HOOK"
            | "REGISTER_DYNAMIC_HID_DETECTOR_PU"
            | "REGISTER_DYNAMIC_HID_DETECTOR_IPU"
    ) {
        return Ok(vec![]);
    }
    let args = args
        .split_once(");")
        .ok_or("unterminated registration")?
        .0
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    let name = resolve(symbols, args[0])?.trim_matches('"').trim();
    if name.is_empty() || name.contains(['"', '\t']) {
        return Err(format!("invalid detector name {name}").into());
    }
    let mut fields = Vec::new();
    let first = if kind == "REGISTER_WOOTING_DETECTOR" {
        1
    } else {
        2
    };
    for token in args.get(first..).ok_or("missing detector callback")? {
        let field = match *token {
            "HID_PID_ANY" => "*".to_owned(),
            "HID_API_BUS_USB" => "USB".to_owned(),
            "HID_API_BUS_BLUETOOTH" => "Bluetooth".to_owned(),
            key => format!(
                "{:04X}",
                number(resolve(symbols, key)?).ok_or("invalid number")?
            ),
        };
        fields.push(field);
    }
    let emit = |transport: &str, ids: &str, rule: &str| {
        format!("{name}\t{transport}\t{ids}\t{rule}\t{driver}")
    };
    let row = match (kind, fields.as_slice()) {
        ("REGISTER_WOOTING_DETECTOR", [vid, pid]) => {
            let base = u16::from_str_radix(pid, 16)?;
            return Ok((0..=2)
                .map(|variant| emit("HID", &format!("{vid}:{:04X}", base | variant), "-"))
                .collect());
        }
        ("REGISTER_USB_SERIAL_DETECTOR", [vid, pid]) => {
            emit("Serial", &format!("{vid}:{pid}"), "-")
        }
        ("REGISTER_I2C_PCI_DETECTOR", [vid, pid, sv, sp, addr]) => emit(
            "PCI",
            &format!("{vid}:{pid} {sv}:{sp}"),
            &format!("I2C={addr}"),
        ),
        ("REGISTER_I2C_DRAM_DETECTOR", [vendor, ddr]) => {
            emit("DRAM", &format!("{vendor}:{ddr}"), "JEDEC")
        }
        ("REGISTER_I2C_DETECTOR", []) => emit("I2C", "-", "-"),
        ("REGISTER_DETECTOR", []) => emit("Custom", "-", "-"),
        ("REGISTER_DYNAMIC_DETECTOR", []) => emit("Dynamic", "-", "-"),
        ("REGISTER_HID_DETECTOR_PU_ONLY", [page, usage]) => {
            emit("HID", "*:*", &format!("P={page} U={usage}"))
        }
        (key, [vid, pid, rest @ ..]) if key.starts_with("REGISTER_HID_") => {
            let suffix = key
                .strip_prefix("REGISTER_HID_DETECTOR")
                .or_else(|| key.strip_prefix("REGISTER_HID_WRAPPED_DETECTOR"))
                .ok_or("unknown HID registration")?
                .trim_start_matches('_');
            if !matches!(suffix, "" | "I" | "P" | "IP" | "PU" | "IPU" | "BP" | "BPU")
                || suffix.len() != rest.len()
            {
                return Err(format!("invalid HID selectors {key}").into());
            }
            let rule = suffix
                .chars()
                .zip(rest)
                .map(|(c, id)| format!("{c}={id}"))
                .collect::<Vec<_>>()
                .join(" ");
            emit(
                "HID",
                &format!("{vid}:{pid}"),
                if rule.is_empty() { "-" } else { &rule },
            )
        }
        _ => return Err(format!("unhandled {kind} {fields:?}").into()),
    };
    Ok(vec![row])
}

fn platform(file: &Path, conditions: &[&str]) -> Result<&'static str> {
    let path = file
        .file_name()
        .and_then(|p| p.to_str())
        .ok_or("invalid file name")?;
    Ok(match conditions {
        ["#ifdef _WIN32"] => "Windows",
        ["!_WIN32"] => "Linux/macOS",
        ["#if defined(_WIN32) || defined(__APPLE__)"] => "Windows/macOS",
        ["#ifdef __linux__"] => "Linux",
        ["#ifdef ENABLE_UNTESTED_MYSTIC_LIGHT"] => "Opt-in",
        [] if path.ends_with("_Windows_Linux.cpp") => "Windows/Linux",
        [] if path.ends_with("_Windows.cpp") => "Windows",
        [] if path.ends_with("_Linux.cpp") => "Linux",
        [] => "-",
        _ => return Err(format!("unhandled detector condition {conditions:?}").into()),
    })
}

// The custom NVAPI hook enumerates a second, explicit PCI table. Keep its
// channel semantics separate from SMBus even for identical PCI identities.
fn nvapi_row(line: &str, symbols: &Symbols) -> Result<String> {
    let fields = line
        .trim_end_matches(',')
        .trim_matches(['{', '}'])
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    let [
        vendor,
        device,
        subvendor,
        subdevice,
        "NVIDIA_ILLUMINATION_V1",
        flag,
        label,
    ] = fields.as_slice()
    else {
        return Err("unsupported NVAPI table row".into());
    };
    let id = |key: &str| -> Result<u16> {
        number(resolve(symbols, key)?).ok_or_else(|| "invalid NVAPI ID".into())
    };
    let mode = match *flag {
        "TREATS_RGBW_AS_RGB" => "RGB",
        "TREATS_RGBW_AS_RGBW" => "RGBW",
        _ => return Err("unexpected NVAPI mode".into()),
    };
    let name = label
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("invalid NVAPI label")?;
    Ok(format!(
        "{name}\tPCI\t{:04X}:{:04X} {:04X}:{:04X}\tNVAPI={mode}\tnvidia-illumination\tWindows/Linux",
        id(vendor)?,
        id(device)?,
        id(subvendor)?,
        id(subdevice)?
    ))
}

fn shared_symbols(root: &Path) -> Result<Symbols> {
    let mut shared = Symbols::new();
    for path in ["pci_ids/pci_ids.h", "SPDAccessor/SPDCommon.h"] {
        define(
            &mut shared,
            &uncomment(&fs::read_to_string(root.join(path))?),
        );
    }
    Ok(shared)
}

pub(super) fn run(root: &Path, write: bool) -> Result<()> {
    compare_reference(root)?;
    let shared = shared_symbols(root)?;
    let mut all = Vec::new();
    let mut sources = 0;
    for &(family, driver) in PORTED_FAMILIES {
        let mut paths = Vec::new();
        files(&root.join("Controllers").join(family), &mut paths)?;
        let mut headers = Symbols::new();
        for path in paths
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "h"))
        {
            define(
                &mut headers,
                &uncomment(&String::from_utf8_lossy(&fs::read(path)?)),
            );
        }
        let before = all.len();
        for path in paths
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "cpp"))
        {
            let text = uncomment(&String::from_utf8_lossy(&fs::read(path)?));
            if !text.contains("REGISTER_") {
                continue;
            }
            let mut symbols = Symbols::new();
            define(&mut symbols, &text);
            for table in [&headers, &shared] {
                for (key, values) in table {
                    if !symbols.contains_key(key) {
                        symbols.insert(key.clone(), values.clone());
                    }
                }
            }
            let mut found = false;
            let mut conditions = Vec::new();
            for (offset, line) in text.lines().map(str::trim).enumerate() {
                if line.starts_with("#if") {
                    conditions.push(line);
                } else if line.starts_with("#endif") {
                    conditions.pop();
                } else if line.starts_with("#else") {
                    let last = conditions.pop();
                    conditions.push(if last == Some("#ifdef _WIN32") {
                        "!_WIN32"
                    } else {
                        "unknown else"
                    });
                } else if line.starts_with("#elif") {
                    conditions.pop();
                    conditions.push(line);
                }
                if driver == "nvidia-illumination"
                    && line.starts_with('{')
                    && line.contains("NVIDIA_ILLUMINATION_")
                {
                    all.push(nvapi_row(line, &symbols)?);
                } else if line.starts_with("REGISTER_") {
                    let entries = rows(line, &symbols, driver)
                        .map_err(|e| format!("{}:{} {e}", path.display(), offset + 1))?;
                    for entry in entries {
                        all.push(format!("{entry}\t{}", platform(path, &conditions)?));
                    }
                    if line.contains("DETECTOR") {
                        found = true;
                    }
                }
            }
            sources += usize::from(found);
        }
        if before == all.len() && family != "CorsairController" {
            return Err(format!("missing registrations for {family}").into());
        }
    }
    all.sort();
    let mut text = format!(
        "# OpenRGB {UPSTREAM_COMMIT} | GPL-2.0-or-later | cargo xtask hardware-catalog\n# Name\tTransport\tIdentifiers\tSelectors\tRust driver\tSource condition\n"
    );
    for row in &all {
        writeln!(text, "{row}")?;
    }
    let output = repository_root()?.join(CATALOG);
    if sources != 250 || all.len() != 2314 {
        return Err("unexpected registration or source count for the December pin".into());
    }
    println!(
        "{} registrations from {sources} translation units",
        all.len()
    );
    if write {
        fs::write(output, text)?;
    } else if fs::read_to_string(output)?.replace("\r\n", "\n") != text {
        return Err("hardware catalog differs from the reference".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unexpected_registration_syntax_never_becomes_a_looser_match() {
        for source in [
            r#"REGISTER_HID_DETECTOR("Only a name");"#,
            r#"REGISTER_HID_DETECTOR_IP("No page", f, 1, 2, 3);"#,
            r#"REGISTER_HID_DETECTOR("Unknown", f, VID, 2);"#,
            r#"REGISTER_HID_DETECTOR_X("Unknown rule", f, 1, 2, 3);"#,
        ] {
            assert!(rows(source, &Symbols::new(), "test").is_err());
        }
        assert!(platform(Path::new("Detect.cpp"), &["#if UNKNOWN"]).is_err());
    }

    #[test]
    fn emulated_ids_and_wrapped_endpoints_keep_their_constraints() {
        let symbols = Symbols::new();
        let variants = rows(
            r#"REGISTER_WOOTING_DETECTOR("Test", 0x1234, 0x5000);"#,
            &symbols,
            "test",
        )
        .unwrap();
        assert_eq!(variants.len(), 3);
        assert!(variants[2].contains("1234:5002"));
        assert_eq!(
            rows(
                r#"REGISTER_HID_WRAPPED_DETECTOR_I("Test", f, 1, 2, 4);"#,
                &symbols,
                "test"
            )
            .unwrap(),
            ["Test\tHID\t0001:0002\tI=0004\ttest"]
        );
    }
}
