//! Named lighting profiles with optional local mouse settings. No hardware access.
mod mouse;
mod mouse_cli;
pub(super) use mouse_cli::{USAGE as MOUSE_USAGE, dispatch as mouse_command};

use std::env;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use openrustygb_domain::{DeviceProfile, Effect, Lighting, validate_profile_name as validate};
use openrustygb_protocol::{Json, decode_profile, encode_profile};
use tempfile::NamedTempFile;

const VERSION: i64 = 6;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;

fn config_root() -> Result<PathBuf, String> {
    let root = if let Some(dir) = env::var_os("OPENRUSTYGB_CONFIG_DIR") {
        PathBuf::from(dir)
    } else {
        let home = || env::var_os("HOME").map(PathBuf::from);
        let base = if cfg!(windows) {
            env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            home().map(|dir| dir.join("Library/Application Support"))
        } else {
            env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .or_else(|| home().map(|dir| dir.join(".config")))
        };
        base.ok_or("No user configuration directory is available.")?
            .join("OpenRustyGB")
    };
    if !root.is_absolute() {
        return Err("The configuration directory must be an absolute path.".into());
    }
    Ok(root)
}

pub(super) fn list() -> Result<Vec<String>, String> {
    names(&config_root()?.join("profiles"), MAX_ENTRIES)
}

pub(super) fn load(name: &str) -> Result<[u8; 3], String> {
    load_lighting(name).map(|light| light.color)
}

pub(super) fn load_lighting(name: &str) -> Result<Lighting, String> {
    load_profile(name).map(|profile| profile.lighting)
}

pub(super) fn save(name: &str, light: Lighting) -> Result<(), String> {
    save_profile(name, light.into())
}

pub(super) fn load_profile(name: &str) -> Result<DeviceProfile, String> {
    read(&config_root()?.join("profiles"), name)
}

pub(super) fn save_profile(name: &str, profile: DeviceProfile) -> Result<(), String> {
    create(&config_root()?.join("profiles"), name, profile)
}

fn link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn disk_error(error: impl std::fmt::Display) -> String {
    format!("Profile storage error: {error}")
}

fn directory_exists(dir: &Path) -> Result<bool, String> {
    match dir.symlink_metadata() {
        Ok(meta) if meta.is_dir() && !link(&meta) => Ok(true),
        Ok(_) => Err("The profiles path must be a directory without a link.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(disk_error(error)),
    }
}

fn names(dir: &Path, limit: usize) -> Result<Vec<String>, String> {
    if !directory_exists(dir)? {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for (index, entry) in fs::read_dir(dir).map_err(disk_error)?.enumerate() {
        if index >= limit {
            return Err("The profiles folder is full. The limit is 4096 entries.".into());
        }
        let entry = entry.map_err(disk_error)?;
        let file = entry.file_name();
        if let Some(name) = file.to_str().and_then(|file| file.strip_suffix(".json"))
            && validate(name).is_ok()
        {
            // DirEntry metadata never follows links and uses the directory
            // enumeration's cached attributes on Windows. Recheck on open.
            match entry.metadata() {
                Ok(meta) if meta.is_file() && !link(&meta) => result.push(name.to_owned()),
                Ok(_) => {}
                // A concurrent rename or deletion should not hide the other profiles.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(disk_error(error)),
            }
        }
    }
    result.sort_unstable();
    Ok(result)
}

fn create(dir: &Path, name: &str, profile: DeviceProfile) -> Result<(), String> {
    validate(name)?;
    let light = profile.lighting;
    if profile.mouse.is_some_and(|setup| !setup.is_valid()) {
        return Err("Invalid mouse settings.".into());
    }
    if !light.is_valid() {
        return Err("Brightness must be 0–100 and the period must be 500–10000 ms.".into());
    }
    if !directory_exists(dir)? {
        fs::create_dir_all(dir).map_err(disk_error)?;
    }
    // Reserve room for the new entry, including non-profile files in the count.
    let folded = name.to_lowercase();
    if names(dir, MAX_ENTRIES - 1)?
        .iter()
        .any(|saved| saved.to_lowercase() == folded)
    {
        return Err("This profile already exists. Choose a new name.".into());
    }
    // OpenRGB stores the red channel in the low byte. A base color works
    // offline without inventing a controller identity or a device snapshot.
    let pack = |[r, g, b]: [u8; 3]| Json::Int(i64::from(u32::from_le_bytes([r, g, b, 0])));
    let mut options = vec![
        (
            "effect".into(),
            Json::String(effect_name(light.effect).into()),
        ),
        ("brightness".into(), Json::Int(i64::from(light.brightness))),
        ("period_ms".into(), Json::Int(i64::from(light.period_ms))),
    ];
    if let Effect::Alternating(second) = light.effect {
        options.push(("second_color".into(), pack(second)));
    }
    if let Some(setup) = profile.mouse {
        options.push((mouse::KEY.into(), mouse::encode(setup)));
    }
    let document = Json::Object(vec![
        ("profile_version".into(), Json::Int(VERSION)),
        ("profile_name".into(), Json::String(name.to_owned())),
        ("base_color".into(), pack(light.color)),
        ("controllers".into(), Json::Array(Vec::new())),
        ("openrustygb".into(), Json::Object(options)),
    ]);
    let mut temp = NamedTempFile::new_in(dir).map_err(disk_error)?;
    temp.write_all(encode_profile(&document).as_bytes())
        .map_err(disk_error)?;
    temp.as_file().sync_all().map_err(disk_error)?;
    temp.persist_noclobber(dir.join(format!("{name}.json")))
        .map_err(|err| {
            if err.error.kind() == io::ErrorKind::AlreadyExists {
                "This profile already exists. Choose a new name.".to_string()
            } else {
                disk_error(err.error)
            }
        })?;
    Ok(())
}

pub(super) fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Solid => "solid",
        Effect::Breathe => "breathe",
        Effect::Alternating(_) => "alternating",
        Effect::Spectrum => "spectrum",
    }
}

pub(super) fn effect(value: &str, second: Option<[u8; 3]>) -> Result<Effect, String> {
    match (value, second) {
        ("alternating", Some(rgb)) => Ok(Effect::Alternating(rgb)),
        ("alternating", None) => Err("Alternating requires a second color.".into()),
        (_, Some(_)) => Err("Only alternating accepts a second color.".into()),
        ("solid", None) => Ok(Effect::Solid),
        ("breathe", None) => Ok(Effect::Breathe),
        ("spectrum", None) => Ok(Effect::Spectrum),
        _ => Err("Choose solid, breathe, alternating or spectrum.".into()),
    }
}

fn unpack(value: &Json) -> Result<[u8; 3], String> {
    let packed = value
        .as_int()
        .filter(|n| (0..=0xff_ffff).contains(n))
        .ok_or("Expected a 24-bit RGB color.")?;
    let [r, g, b, ..] = packed.to_le_bytes();
    Ok([r, g, b])
}

fn read(dir: &Path, name: &str) -> Result<DeviceProfile, String> {
    validate(name)?;
    if !directory_exists(dir)? {
        return Err("Profile not found.".into());
    }
    let path = dir.join(format!("{name}.json"));
    let meta = path.symlink_metadata().map_err(disk_error)?;
    if link(&meta) || !meta.is_file() {
        return Err("Choose a regular profile file without a link.".into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed());
    }
    let file = options.open(path).map_err(disk_error)?;
    let opened = file.metadata().map_err(disk_error)?;
    if !opened.is_file() || link(&opened) {
        return Err("The profile file changed. Refresh the list.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(disk_error)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Profile exceeds 8 MiB.".into());
    }
    let profile = decode_profile(&bytes).map_err(|err| format!("Invalid profile: {err}"))?;
    if profile.object_get("profile_version").and_then(Json::as_int) != Some(VERSION) {
        return Err("Only OpenRGB version 6 JSON profiles are supported.".into());
    }
    let color = unpack(
        profile
            .object_get("base_color")
            .ok_or("Missing base color.")?,
    )?;
    let Some(options) = profile.object_get("openrustygb") else {
        return Ok(Lighting::solid(color).into());
    };
    let number = |key| options.object_get(key).and_then(Json::as_int);
    let light = Lighting {
        color,
        effect: effect(
            options
                .object_get("effect")
                .and_then(Json::as_str)
                .ok_or("Missing lighting effect.")?,
            options.object_get("second_color").map(unpack).transpose()?,
        )?,
        brightness: number("brightness")
            .and_then(|n| n.try_into().ok())
            .ok_or("Invalid brightness.")?,
        period_ms: number("period_ms")
            .and_then(|n| n.try_into().ok())
            .ok_or("Invalid period.")?,
    };
    if !light.is_valid() {
        return Err("Lighting settings are outside the supported range.".into());
    }
    let mouse = options
        .object_get(mouse::KEY)
        .map(mouse::decode)
        .transpose()?;
    Ok(DeviceProfile {
        lighting: light,
        mouse,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_round_trips_without_overwriting_an_existing_one() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("profiles");
        assert_eq!(names(&dir, MAX_ENTRIES).unwrap(), Vec::<String>::new());
        assert!(!dir.exists());
        let name = "Studio 夕";
        let light = Lighting {
            color: [0x12, 0x34, 0xab],
            brightness: 53,
            period_ms: 3200,
            effect: Effect::Breathe,
        };
        create(&dir, name, light.into()).unwrap();
        let file = dir.join(format!("{name}.json"));
        let original = fs::read(&file).unwrap();
        let json = decode_profile(&original).unwrap();
        assert_eq!(json.object_get("base_color"), Some(&Json::Int(0xab_34_12)));
        assert!(create(&dir, name, Lighting::default().into()).is_err());
        assert!(create(&dir, "STUDIO 夕", Lighting::default().into()).is_err());
        assert_eq!(fs::read(file).unwrap(), original);
        assert_eq!(names(&dir, MAX_ENTRIES).unwrap(), [name]);
        assert_eq!(read(&dir, name).unwrap(), light.into());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }

    #[test]
    fn malformed_or_non_color_profiles_are_never_applied() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.json");
        fs::write(&path, r#"{"profile_version":6,"base_color":255}"#).unwrap();
        assert_eq!(
            read(dir.path(), "example").unwrap(),
            Lighting::solid([255, 0, 0]).into()
        );
        for document in [
            r#"{"profile_version":6,"base_color":1,"openrustygb":{"effect":"alternating","brightness":85,"period_ms":4000}}"#,
            r#"{"profile_version":6,"base_color":1,"openrustygb":{"effect":"alternating","second_color":16777216,"brightness":85,"period_ms":4000}}"#,
            r#"{"profile_version":6,"base_color":255,"openrustygb":{"effect":"breathe","brightness":50,"period_ms":0}}"#,
            r#"{"profile_version":7,"base_color":0}"#,
            r#"{"profile_version":6,"base_color":1.0}"#,
            r#"{"profile_version":6,"base_color":-1}"#,
            r#"{"profile_version":6,"base_color":16777216}"#,
            r#"{"profile_version":6,"controllers":[]}"#,
            "{",
        ] {
            fs::write(&path, document).unwrap();
            assert!(read(dir.path(), "example").is_err());
        }
        fs::File::create(&path)
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert!(read(dir.path(), "example").unwrap_err().contains("8 MiB"));
    }

    #[test]
    fn rejects_paths_and_windows_device_names_before_creating_any_files() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("profiles");
        for name in [
            "",
            " ",
            "name ",
            " bad",
            "..",
            "../bad",
            "a\\b",
            "c:bad",
            "aux",
            "CoM1",
            "LPT²",
            "a.json",
            &"a".repeat(65),
        ] {
            assert!(
                create(&dir, name, Lighting::default().into()).is_err(),
                "{name}"
            );
            assert!(read(&dir, name).is_err(), "{name}");
        }
        assert!(!dir.exists());
    }
}
