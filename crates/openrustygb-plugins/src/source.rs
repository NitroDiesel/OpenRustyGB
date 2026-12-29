//! Reads plugin files. This module never runs guest code.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use openrustygb_protocol::{Json, decode_settings};

use crate::{EFFECT_KIND, MANIFEST_API, MAX_MANIFEST_BYTES, MAX_MODULE_BYTES, PluginError};

const MANIFEST_SUFFIX: &str = ".orp.json";
const MODULE_SUFFIX: &str = ".wasm";
const MAX_NAME_CHARS: usize = 128;

/// A plugin name with its unvalidated module bytes.
pub(crate) struct Source {
    pub(crate) name: String,
    pub(crate) wasm: Vec<u8>,
}

/// Read an explicit `.wasm` path, or the module that a manifest opts in.
pub(crate) fn read(path: &Path) -> Result<Source, PluginError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(PluginError::Extension)?;
    if has_suffix(file_name, MODULE_SUFFIX) {
        return Ok(Source {
            name: file_name.to_owned(),
            wasm: read_file(path, MAX_MODULE_BYTES)?,
        });
    }
    if !has_suffix(file_name, MANIFEST_SUFFIX) {
        return Err(PluginError::Extension);
    }
    let manifest = parse_manifest(&read_file(path, MAX_MANIFEST_BYTES)?)?;
    Ok(Source {
        name: manifest.name,
        wasm: read_file(&path.with_file_name(manifest.module), MAX_MODULE_BYTES)?,
    })
}

/// Execution identity of a manifest. Inspecting this never opens a module.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    name: String,
    module: String,
}

impl Manifest {
    /// Validate the metadata without reading any other file.
    ///
    /// # Errors
    /// Refuses oversized manifests, unsupported kinds and invalid module names.
    pub fn inspect(bytes: &[u8]) -> Result<Self, PluginError> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(PluginError::TooLarge(MAX_MANIFEST_BYTES));
        }
        parse_manifest(bytes)
    }

    /// Open the module for the entry that the user selected in a scan.
    ///
    /// # Errors
    /// Rejects an edited name or module selection, unreadable files and
    /// invalid modules. The module itself is first read here, never at scan time.
    pub fn open(&self, path: &Path) -> Result<crate::EffectModule, PluginError> {
        if !path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| has_suffix(n, MANIFEST_SUFFIX))
        {
            return Err(PluginError::Extension);
        }
        if &Self::inspect(&read_file(path, MAX_MANIFEST_BYTES)?)? != self {
            return Err(PluginError::Manifest(
                "effect changed since scan. Check the folder again",
            ));
        }
        let bytes = read_file(&path.with_file_name(&self.module), MAX_MODULE_BYTES)?;
        crate::EffectModule::from_bytes(self.name.clone(), &bytes)
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, PluginError> {
    let value = decode_settings(bytes).map_err(|_| PluginError::Manifest("not valid JSON"))?;
    let api_version = value
        .object_get("api_version")
        .and_then(Json::as_int)
        .ok_or(PluginError::Manifest("api_version must be an integer"))?;
    if api_version != MANIFEST_API {
        return Err(PluginError::ApiVersion(api_version));
    }
    match value.object_get("kind") {
        Some(Json::String(kind)) if kind == EFFECT_KIND => {}
        None | Some(Json::String(_)) => return Err(PluginError::NotAnEffect),
        Some(_) => return Err(PluginError::Manifest("kind must be text")),
    }
    let name = match value.object_get("name") {
        Some(Json::String(name))
            if !name.trim().is_empty()
                && name.chars().count() <= MAX_NAME_CHARS
                && !name.chars().any(char::is_control) =>
        {
            name.clone()
        }
        _ => {
            return Err(PluginError::Manifest(
                "name must be 1 to 128 printable characters",
            ));
        }
    };
    let module = match value.object_get("module") {
        Some(Json::String(module)) if is_module_name(module) => module.clone(),
        _ => {
            return Err(PluginError::Manifest(
                "module must be a plain .wasm file name beside the manifest, \
                 using ASCII letters, digits, '.', '-' and '_'",
            ));
        }
    };
    Ok(Manifest { name, module })
}

/// A bare file name. Separators, drive prefixes and alternate streams all need
/// a character outside this set, so the module cannot leave the folder.
fn is_module_name(name: &str) -> bool {
    has_suffix(name, MODULE_SUFFIX)
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn has_suffix(name: &str, suffix: &str) -> bool {
    name.len()
        .checked_sub(suffix.len())
        .and_then(|start| name.get(start..))
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix))
}

/// Read a regular file, stopping one byte past `limit`.
fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, PluginError> {
    // This does not follow a link, and opening a named pipe could block.
    let file_type = fs::symlink_metadata(path)
        .map_err(|_| PluginError::Unreadable)?
        .file_type();
    if file_type.is_symlink() {
        return Err(PluginError::SymbolicLink);
    }
    if !file_type.is_file() {
        return Err(PluginError::Unreadable);
    }
    let read_limit = u64::try_from(limit).map_or(u64::MAX, |bytes| bytes.saturating_add(1));
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(read_limit).read_to_end(&mut bytes))
        .map_err(|_| PluginError::Unreadable)?;
    if bytes.len() > limit {
        return Err(PluginError::TooLarge(limit));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{Manifest, is_module_name, parse_manifest};
    use crate::PluginError;

    #[test]
    fn manifest_needs_an_explicit_effect_kind() {
        let valid = br#"{"name":"Demo","api_version":1,"kind":"wasm-effect","module":"demo.wasm"}"#;
        assert_eq!(
            parse_manifest(valid),
            Ok(Manifest {
                name: "Demo".to_owned(),
                module: "demo.wasm".to_owned(),
            })
        );
        for metadata_only in [
            &br#"{"name":"Demo","api_version":1}"#[..],
            br#"{"name":"Demo","api_version":1,"module":"demo.wasm"}"#,
            br#"{"name":"Demo","api_version":1,"kind":"theme","module":"demo.wasm"}"#,
        ] {
            assert_eq!(parse_manifest(metadata_only), Err(PluginError::NotAnEffect));
        }
        assert_eq!(
            parse_manifest(br#"{"name":"Demo","api_version":2,"kind":"wasm-effect"}"#),
            Err(PluginError::ApiVersion(2))
        );
    }

    #[test]
    fn malformed_manifests_are_refused() {
        for manifest in [
            &b""[..],
            b"[]",
            br#"{"name":"Demo","kind":"wasm-effect","module":"demo.wasm"}"#,
            br#"{"name":"Demo","api_version":1,"kind":1,"module":"demo.wasm"}"#,
            br#"{"api_version":1,"kind":"wasm-effect","module":"demo.wasm"}"#,
            br#"{"name":"\u001b[2J","api_version":1,"kind":"wasm-effect","module":"demo.wasm"}"#,
            br#"{"name":"Demo","api_version":1,"kind":"wasm-effect"}"#,
            br#"{"name":"Demo","api_version":1,"kind":"wasm-effect","module":"../demo.wasm"}"#,
        ] {
            assert!(
                matches!(parse_manifest(manifest), Err(PluginError::Manifest(_))),
                "accepted {}",
                String::from_utf8_lossy(manifest)
            );
        }
    }

    #[test]
    fn module_names_cannot_leave_the_folder() {
        assert!(is_module_name("demo-1_a.WASM"));
        for name in [
            "",
            ".wasm",
            "..wasm",
            "demo.dll",
            "a/demo.wasm",
            "a\\demo.wasm",
            "C:demo.wasm",
            "demo.txt:x.wasm",
            "/demo.wasm",
            "d\u{e9}mo.wasm",
        ] {
            assert!(!is_module_name(name), "accepted {name:?}");
        }
    }
}
