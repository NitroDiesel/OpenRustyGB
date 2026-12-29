//! Rust plugin host.
//!
//! A plugin is a `.orp.json` manifest. Files whose extension is `so`, `dll`, or
//! `dylib` are refused. This module does not call a dynamic loader.
//!
//! Manifests are untrusted input. File size and the number of directory entries
//! are bounded, and symbolic links are not followed. The JSON decoder checks
//! UTF-8 and nesting depth.

use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use openrustygb_plugins::EffectManifest;
use openrustygb_protocol::{Json, decode_settings};

/// Supported manifest API version. The native `Qt` plugin API is not accepted.
pub const RUST_PLUGIN_API: i64 = 1;

/// Extension of a manifest file, compared without regard to ASCII case.
const MANIFEST_SUFFIX: &str = ".orp.json";
/// Largest manifest that is read. Real manifests are a few hundred bytes.
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// Most directory entries one scan looks at.
const MAX_DIRECTORY_ENTRIES: usize = 4096;

/// One loaded manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PluginRecord {
    /// Plugin name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Short description.
    pub description: String,
    /// Manifest API version.
    pub api_version: i64,
    /// Only entries scanned from a folder can be rendered.
    pub effect: Option<ScannedEffect>,
}

/// The exact file selected in a folder, independent of the editable path field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScannedEffect {
    path: PathBuf,
    manifest: EffectManifest,
}

impl ScannedEffect {
    pub(crate) fn filename(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }

    pub(crate) fn open(
        &self,
    ) -> Result<openrustygb_plugins::EffectModule, openrustygb_plugins::PluginError> {
        self.manifest.open(&self.path)
    }
}

/// Why a file was not loaded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PluginError {
    /// The path is a native or `Qt` plugin binary.
    NativeBinary,
    /// The manifest is not the expected object.
    Manifest,
    /// `api_version` is not the Rust host version.
    ApiVersion(i64),
    /// The file advertises an effect but fails the effect contract.
    InvalidEffect,
    /// The directory could not be read.
    Directory,
    /// The manifest file could not be opened or read.
    Unreadable,
    /// The manifest is a symbolic link, which could point outside the folder.
    SymbolicLink,
    /// The manifest is larger than the host reads.
    TooLarge,
    /// The directory has more entries than one scan looks at.
    TooManyEntries,
}

impl fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NativeBinary => {
                formatter.write_str("native and Qt plugin binaries are not loaded")
            }
            Self::Manifest => formatter.write_str(
                "manifest must be JSON with a text name and an integer api_version; \
                 version and description must be text",
            ),
            Self::ApiVersion(found) => write!(
                formatter,
                "manifest has api_version {found}, but this host supports {RUST_PLUGIN_API}"
            ),
            Self::Directory => formatter.write_str("plugin directory could not be read"),
            Self::InvalidEffect => formatter.write_str("invalid effect name or .wasm file name"),
            Self::Unreadable => formatter.write_str("manifest file could not be read"),
            Self::SymbolicLink => formatter.write_str("symbolic links are not followed"),
            Self::TooLarge => write!(
                formatter,
                "manifest is larger than {} KiB",
                MAX_MANIFEST_BYTES / 1024
            ),
            Self::TooManyEntries => write!(
                formatter,
                "folder has more than {MAX_DIRECTORY_ENTRIES} entries; \
                 choose the plugin folder itself"
            ),
        }
    }
}

impl std::error::Error for PluginError {}

/// Result of scanning one directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Scan {
    /// Manifests that loaded.
    pub loaded: Vec<PluginRecord>,
    /// Files that were refused.
    pub refused: Vec<(String, PluginError)>,
}

/// Parse one manifest. The bytes are text, not a plugin binary.
///
/// # Errors
///
/// Returns an error when the text is too large or is not JSON, a required field is
/// missing, a field has the wrong type, or the API version is not 1.
pub fn load_manifest(bytes: &[u8]) -> Result<PluginRecord, PluginError> {
    record(bytes, None)
}

fn record(bytes: &[u8], path: Option<PathBuf>) -> Result<PluginRecord, PluginError> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(PluginError::TooLarge);
    }
    let value = decode_settings(bytes).map_err(|_| PluginError::Manifest)?;
    let api_version = value
        .object_get("api_version")
        .and_then(Json::as_int)
        .ok_or(PluginError::Manifest)?;
    if api_version != RUST_PLUGIN_API {
        return Err(PluginError::ApiVersion(api_version));
    }
    let name = text_field(&value, "name")?.ok_or(PluginError::Manifest)?;
    if name.trim().is_empty() {
        return Err(PluginError::Manifest);
    }
    let effect = if value.object_get("kind").and_then(Json::as_str)
        == Some(openrustygb_plugins::EFFECT_KIND)
    {
        let manifest = EffectManifest::inspect(bytes).map_err(|_| PluginError::InvalidEffect)?;
        path.map(|path| ScannedEffect { path, manifest })
    } else {
        None
    };
    Ok(PluginRecord {
        effect,
        name,
        version: text_field(&value, "version")?.unwrap_or_else(|| "0".to_string()),
        description: text_field(&value, "description")?.unwrap_or_default(),
        api_version,
    })
}

/// Scan a directory. Native extensions are refused before their bytes are parsed.
///
/// Both result lists follow file name order, so repeated scans agree.
///
/// # Errors
///
/// Returns [`PluginError::Directory`] when the directory cannot be read and
/// [`PluginError::TooManyEntries`] when it is too large to be a plugin folder.
/// Individual files are recorded in [`Scan::refused`] instead.
pub fn scan_directory(directory: &Path) -> Result<Scan, PluginError> {
    let mut candidates = Vec::new();
    let entries = fs::read_dir(directory).map_err(|_| PluginError::Directory)?;
    for (index, entry) in entries.enumerate() {
        if index >= MAX_DIRECTORY_ENTRIES {
            return Err(PluginError::TooManyEntries);
        }
        let entry = entry.map_err(|_| PluginError::Directory)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_native_binary(&name) || is_manifest_name(&name) {
            candidates.push((name, entry.path()));
        }
    }
    candidates.sort();

    let mut scan = Scan {
        loaded: Vec::new(),
        refused: Vec::new(),
    };
    for (name, path) in candidates {
        // This does not follow a link, so the target is never touched.
        let file_type = fs::symlink_metadata(&path).map(|metadata| metadata.file_type());
        let result = match file_type {
            Ok(found) if found.is_dir() => continue,
            _ if is_native_binary(&name) => Err(PluginError::NativeBinary),
            Ok(found) if found.is_symlink() => Err(PluginError::SymbolicLink),
            Ok(found) if found.is_file() => {
                read_manifest(&path).and_then(|bytes| record(&bytes, Some(path)))
            }
            // Opening a named pipe would block, so other file types are not opened.
            _ => Err(PluginError::Unreadable),
        };
        match result {
            Ok(record) => scan.loaded.push(record),
            Err(error) => scan.refused.push((name, error)),
        }
    }
    Ok(scan)
}

/// Whether a file name ends with the manifest suffix.
pub(crate) fn is_manifest_name(name: &str) -> bool {
    name.len()
        .checked_sub(MANIFEST_SUFFIX.len())
        .and_then(|start| name.get(start..))
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(MANIFEST_SUFFIX))
}

/// Read a file, stopping one byte past the size limit.
fn read_manifest(path: &Path) -> Result<Vec<u8>, PluginError> {
    let limit = u64::try_from(MAX_MANIFEST_BYTES + 1).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut bytes))
        .map_err(|_| PluginError::Unreadable)?;
    Ok(bytes)
}

/// Text stored under `key`. A value of another type is an error, not a default.
fn text_field(value: &Json, key: &str) -> Result<Option<String>, PluginError> {
    match value.object_get(key) {
        None => Ok(None),
        Some(Json::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(PluginError::Manifest),
    }
}

fn is_native_binary(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("so")
            || extension.eq_ignore_ascii_case("dll")
            || extension.eq_ignore_ascii_case("dylib")
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A directory that is removed when the test ends, including on failure.
    pub(crate) struct TempDir(PathBuf);

    impl TempDir {
        pub(crate) fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos());
            let path = std::env::temp_dir().join(format!(
                "openrustygb-ui-{stamp}-{}",
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }

        pub(crate) fn write(&self, name: &str, bytes: &[u8]) {
            fs::write(self.0.join(name), bytes).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::test_support::TempDir;
    use super::{
        MAX_DIRECTORY_ENTRIES, MAX_MANIFEST_BYTES, PluginError, load_manifest, scan_directory,
    };

    const DEMO: &[u8] =
        br#"{"name":"Demo","version":"1.0","description":"Rust plugin","api_version":1}"#;

    #[test]
    fn only_a_scanned_effect_can_render_and_its_target_cannot_change() {
        const WAVE: &[u8] =
            br#"{"name":"Wave","api_version":1,"kind":"wasm-effect","module":"wave.wasm"}"#;
        let folder = TempDir::new();
        folder.write("a.orp.json", WAVE);
        folder.write("b.orp.json", DEMO);
        folder.write(
            "c.orp.json",
            br#"{"name":"Bad","api_version":1,"kind":"wasm-effect","module":"../wave.wasm"}"#,
        );
        assert!(load_manifest(WAVE).unwrap().effect.is_none());
        let scan = scan_directory(folder.path()).unwrap();
        assert_eq!(scan.loaded.len(), 2);
        assert_eq!(
            scan.refused,
            [("c.orp.json".into(), PluginError::InvalidEffect)]
        );
        assert!(scan.loaded[1].effect.is_none());
        let entry = scan.loaded[0].effect.as_ref().unwrap();
        assert_eq!(entry.filename(), "a.orp.json");
        // A scan succeeds even when the module is absent. Only rendering reads it.
        assert_eq!(
            entry.open().unwrap_err(),
            openrustygb_plugins::PluginError::Unreadable
        );
        folder.write(
            "a.orp.json",
            br#"{"name":"Wave","api_version":1,"kind":"wasm-effect","module":"new.wasm"}"#,
        );
        assert!(matches!(
            entry.open(),
            Err(openrustygb_plugins::PluginError::Manifest(_))
        ));
        folder.write("a.orp.json", DEMO);
        assert_eq!(
            entry.open().unwrap_err(),
            openrustygb_plugins::PluginError::NotAnEffect
        );
    }

    #[test]
    fn native_binaries_are_refused_and_manifests_load() {
        let directory = TempDir::new();
        directory.write(
            "demo.so",
            b"QPluginLoader org.openrgb.OpenRGBPluginInterface",
        );
        directory.write("demo.DLL", b"Qt plugin");
        directory.write("demo.orp.json", DEMO);
        directory.write(
            "old.orp.json",
            br#"{"name":"Old","version":"5","api_version":5}"#,
        );
        directory.write("notes.txt", b"ignored");

        let scan = scan_directory(directory.path()).unwrap();
        assert_eq!(scan.loaded.len(), 1);
        assert_eq!(scan.loaded[0].name, "Demo");
        assert_eq!(
            scan.refused,
            [
                ("demo.DLL".to_string(), PluginError::NativeBinary),
                ("demo.so".to_string(), PluginError::NativeBinary),
                ("old.orp.json".to_string(), PluginError::ApiVersion(5)),
            ]
        );
        assert!(load_manifest(b"{\"api_version\":1}").is_err());
    }

    #[test]
    fn scan_order_follows_file_names_and_ignores_suffix_case() {
        let directory = TempDir::new();
        for name in ["c.orp.json", "a.ORP.JSON", "b.orp.json"] {
            let manifest = format!(r#"{{"name":"{name}","api_version":1}}"#);
            directory.write(name, manifest.as_bytes());
        }
        fs::create_dir(directory.path().join("folder.orp.json")).unwrap();

        let scan = scan_directory(directory.path()).unwrap();
        let names: Vec<_> = scan
            .loaded
            .iter()
            .map(|plugin| plugin.name.as_str())
            .collect();
        assert_eq!(names, ["a.ORP.JSON", "b.orp.json", "c.orp.json"]);
        assert!(
            scan.refused.is_empty(),
            "Unexpected refusals: {:?}",
            scan.refused
        );
    }

    #[test]
    fn oversized_manifest_is_refused_at_the_byte_limit() {
        let mut manifest = DEMO.to_vec();
        manifest.resize(MAX_MANIFEST_BYTES, b' ');
        assert!(load_manifest(&manifest).is_ok());
        manifest.push(b' ');
        assert_eq!(load_manifest(&manifest), Err(PluginError::TooLarge));

        let directory = TempDir::new();
        directory.write("big.orp.json", &manifest);
        let scan = scan_directory(directory.path()).unwrap();
        assert_eq!(
            scan.refused,
            [("big.orp.json".to_string(), PluginError::TooLarge)]
        );
    }

    #[test]
    fn hostile_nesting_is_an_error_and_not_a_stack_overflow() {
        assert_eq!(
            load_manifest(&vec![b'['; MAX_MANIFEST_BYTES]),
            Err(PluginError::Manifest)
        );
    }

    #[test]
    fn unicode_and_byte_order_mark_load_and_wrong_types_do_not() {
        let marked = "\u{FEFF}{\"name\":\"Café 键盘\",\"api_version\":1}";
        let plugin = load_manifest(marked.as_bytes()).unwrap();
        assert_eq!(plugin.name, "Café 键盘");
        assert_eq!(
            (plugin.version.as_str(), plugin.description.as_str()),
            ("0", "")
        );
        for manifest in [
            &br#"{"name":"Demo","version":2,"api_version":1}"#[..],
            br#"{"name":"Demo","description":[],"api_version":1}"#,
            br#"{"name":"  ","api_version":1}"#,
            br#"{"name":"Demo","api_version":"1"}"#,
            br#"["Demo"]"#,
            b"",
        ] {
            assert_eq!(load_manifest(manifest), Err(PluginError::Manifest));
        }
    }

    #[test]
    fn missing_and_overfull_directories_are_errors() {
        let directory = TempDir::new();
        assert_eq!(
            scan_directory(&directory.path().join("missing")),
            Err(PluginError::Directory)
        );
        for index in 0..=MAX_DIRECTORY_ENTRIES {
            directory.write(&format!("{index}.txt"), b"");
        }
        assert_eq!(
            scan_directory(directory.path()),
            Err(PluginError::TooManyEntries)
        );
    }

    #[test]
    fn linked_manifests_are_refused_without_reading_the_target() {
        let outside = TempDir::new();
        outside.write("target.orp.json", DEMO);
        let directory = TempDir::new();
        let links = [
            (outside.path().join("target.orp.json"), "a.orp.json"),
            (outside.path().join("missing"), "b.orp.json"),
        ];
        for (target, link) in links {
            if !link_file(&target, &directory.path().join(link)) {
                eprintln!("skipped: this account cannot create symbolic links");
                return;
            }
        }
        let scan = scan_directory(directory.path()).unwrap();
        assert!(
            scan.loaded.is_empty(),
            "Unexpected manifests: {:?}",
            scan.loaded
        );
        assert_eq!(
            scan.refused,
            [
                ("a.orp.json".to_string(), PluginError::SymbolicLink),
                ("b.orp.json".to_string(), PluginError::SymbolicLink),
            ]
        );
    }

    #[cfg(unix)]
    fn link_file(target: &Path, link: &Path) -> bool {
        std::os::unix::fs::symlink(target, link).is_ok()
    }

    /// Windows needs Developer Mode or elevation to create a link.
    #[cfg(windows)]
    fn link_file(target: &Path, link: &Path) -> bool {
        std::os::windows::fs::symlink_file(target, link).is_ok()
    }
}
