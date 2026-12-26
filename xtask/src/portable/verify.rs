//! Checks a portable zip in memory. Nothing is written to disk or executed.

use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use zip::ZipArchive;

use super::binary::BinaryInfo;
use super::manifest::Manifest;
use super::{
    LICENSE_NAME, MANIFEST_NAME, MAX_EXE_BYTES, MAX_TEXT_BYTES, Platform, WARNING_NAME, binary,
    hash_reader, launcher, read_bounded, sha256, sidecar_path,
};

const MAX_ZIP_BYTES: u64 = MAX_EXE_BYTES + 5 * MAX_TEXT_BYTES;
const END_RECORD_BYTES: u8 = 22;

#[derive(Debug)]
pub struct Verified {
    pub sha256: String,
    pub files: usize,
}

struct PackageName<'a> {
    root: &'a str,
    platform: Platform,
    version: &'a str,
    timestamp: &'a str,
    exe_hash_prefix: &'a str,
}

impl<'a> PackageName<'a> {
    /// `openrustygb-<version>-dev-<platform>-<yyyyMMddTHHmmssfffZ>-<hash8>.zip`
    fn parse(file_name: &'a str) -> Option<Self> {
        let root = file_name.strip_suffix(".zip")?;
        let (rest, exe_hash_prefix) = root.rsplit_once('-')?;
        let (rest, timestamp) = rest.rsplit_once('-')?;
        let rest = rest.strip_prefix("openrustygb-")?;
        let (version, platform) = Platform::ALL.into_iter().find_map(|platform| {
            let suffix = format!("-dev-{}", platform.key());
            Some((rest.strip_suffix(suffix.as_str())?, platform))
        })?;
        let (date, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
        let is_number = |text: &str, length| {
            text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())
        };
        let valid = !version.is_empty()
            && version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
            && is_number(date, 8)
            && is_number(time, 9)
            && is_hex(exe_hash_prefix, 8);
        valid.then_some(Self {
            root,
            platform,
            version,
            timestamp,
            exe_hash_prefix,
        })
    }
}

pub fn verify(zip_path: &Path) -> Result<Verified, Box<dyn Error>> {
    let file_name = zip_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the package path has no file name")?;
    let name = PackageName::parse(file_name).ok_or("unexpected portable package name")?;

    // One handle serves hashing and reading, so both see the same file.
    let mut file = File::open(zip_path)
        .map_err(|error| format!("cannot open {}: {error}", zip_path.display()))?;
    if file.metadata()?.len() > MAX_ZIP_BYTES {
        return Err("oversized package".into());
    }
    let zip_hash = hash_reader(&mut file)?;
    let sidecar = sidecar_path(zip_path);
    let checksum = File::open(&sidecar)
        .map_err(|error| format!("cannot open {}: {error}", sidecar.display()))?;
    let checksum = String::from_utf8(read_bounded(checksum, 1024, "checksum file")?)?;
    if checksum.trim() != format!("{zip_hash}  {file_name}") {
        return Err(format!("zip checksum mismatch: {file_name}").into());
    }

    let expected = name.platform.files();
    check_entry_count(&mut file, expected.len())?;
    let mut archive = ZipArchive::new(BufReader::new(file))?;
    if archive.len() != expected.len() {
        return Err("duplicate zip entries".into());
    }

    // Entry names must match this fixed list, so no other path is accepted.
    let mut contents = Vec::with_capacity(expected.len());
    for path in expected {
        let entry = archive
            .by_name(&format!("{}/{path}", name.root))
            .map_err(|error| format!("cannot read package entry {path}: {error}"))?;
        if !entry.is_file() || entry.encrypted() {
            return Err(format!("package entry is not a plain file: {path}").into());
        }
        if name.platform != Platform::Windows
            && name.platform.is_executable(path)
            && entry.unix_mode().is_none_or(|mode| mode & 0o111 != 0o111)
        {
            return Err(format!("package entry is not executable: {path}").into());
        }
        let limit = if path == name.platform.exe_path() {
            MAX_EXE_BYTES
        } else {
            MAX_TEXT_BYTES
        };
        // Reading to the end also checks the entry's CRC.
        contents.push((path, read_bounded(entry, limit, path)?));
    }
    check_contents(&name, &contents)?;
    Ok(Verified {
        sha256: zip_hash,
        files: contents.len(),
    })
}

/// The zip reader merges entries with equal names, so check the stored count.
fn check_entry_count(file: &mut File, expected: usize) -> Result<(), Box<dyn Error>> {
    let mut end = [0; END_RECORD_BYTES as usize];
    file.seek(SeekFrom::End(-i64::from(END_RECORD_BYTES)))
        .map_err(|_| "not a zip file")?;
    file.read_exact(&mut end)?;
    file.rewind()?;
    if !end.starts_with(b"PK\x05\x06") || end[20..] != [0, 0] {
        return Err("not a plain zip file, or it has a trailing comment".into());
    }
    if usize::from(u16::from_le_bytes([end[10], end[11]])) != expected {
        return Err("unexpected zip entry count".into());
    }
    Ok(())
}

fn check_contents(
    name: &PackageName<'_>,
    contents: &[(&str, Vec<u8>)],
) -> Result<(), Box<dyn Error>> {
    let bytes_of = |path: &str| {
        contents
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.as_slice())
            .ok_or_else(|| format!("missing package entry: {path}"))
    };
    let manifest: Manifest = serde_json::from_slice(bytes_of(MANIFEST_NAME)?)
        .map_err(|error| format!("invalid {MANIFEST_NAME}: {error}"))?;

    if manifest.files.len() != contents.len() - 1 {
        return Err("invalid manifest file count".into());
    }
    for (path, bytes) in contents.iter().filter(|(path, _)| *path != MANIFEST_NAME) {
        let listed = manifest
            .files
            .iter()
            .find(|file| file.path == *path)
            .ok_or_else(|| format!("missing manifest entry: {path}"))?;
        if listed.bytes != u64::try_from(bytes.len())? || listed.sha256 != sha256(bytes) {
            return Err(format!("manifest checksum mismatch: {path}").into());
        }
    }

    check_identity(name, &manifest)?;
    let binary = check_executable(name, &manifest, bytes_of(name.platform.exe_path())?)?;
    check_dependencies(&manifest)?;

    if manifest.license != "GPL-2.0-only" || !is_gpl2(bytes_of(LICENSE_NAME)?) {
        return Err(format!("{LICENSE_NAME} is not GPL version 2").into());
    }
    if !String::from_utf8_lossy(bytes_of(WARNING_NAME)?).contains("EXPERIMENTAL") {
        return Err(format!("{WARNING_NAME} lacks the experimental warning").into());
    }
    let path = name.platform.launcher_path();
    if bytes_of(path)? != launcher(&binary, name.version).as_bytes() {
        return Err(format!("the launcher differs from the checked-in template: {path}").into());
    }
    Ok(())
}

fn check_identity(name: &PackageName<'_>, manifest: &Manifest) -> Result<(), Box<dyn Error>> {
    if manifest.schema != 1 {
        return Err("unsupported manifest schema".into());
    }
    if manifest.release || manifest.channel != "local-development" {
        return Err("the manifest must mark this as a non-release build".into());
    }
    if manifest.name != "openrustygb"
        || manifest.version != name.version
        || manifest.target != name.platform.triple()
        || !same_second(&manifest.created_utc, name.timestamp)
    {
        return Err("the manifest does not match the package name".into());
    }
    let source = &manifest.source;
    if !(is_hex(&source.commit, 40) || is_hex(&source.commit, 64))
        || !is_hex(&source.cargo_lock_sha256, 64)
    {
        return Err("the manifest lacks source provenance".into());
    }
    Ok(())
}

fn check_executable(
    name: &PackageName<'_>,
    manifest: &Manifest,
    exe: &[u8],
) -> Result<BinaryInfo, Box<dyn Error>> {
    let listed = &manifest.executable;
    if listed.path != name.platform.exe_path()
        || listed.sha256 != sha256(exe)
        || !listed.sha256.starts_with(name.exe_hash_prefix)
    {
        return Err("executable checksum mismatch".into());
    }
    let binary = binary::inspect(exe)?;
    if binary.platform != name.platform {
        return Err("the executable is for another platform".into());
    }
    binary.check_imports()?;
    if !same_names(binary.platform, &listed.imported_dlls, &binary.imports)
        || !same_names(
            binary.platform,
            &listed.delay_loaded_dlls,
            &binary.delay_imports,
        )
    {
        return Err("the manifest's library imports differ from the executable".into());
    }
    Ok(binary)
}

fn check_dependencies(manifest: &Manifest) -> Result<(), Box<dyn Error>> {
    let packages = &manifest.dependencies.packages;
    let mut apps = packages
        .iter()
        .filter(|package| package.name == "openrustygb");
    if apps.next().map(|app| &app.version) != Some(&manifest.version) || apps.next().is_some() {
        return Err("the dependency list lacks the openrustygb package".into());
    }
    if packages
        .iter()
        .any(|package| package.version.is_empty() || package.license.is_empty())
    {
        return Err("a dependency lacks a version or license entry".into());
    }
    Ok(())
}

fn is_gpl2(license: &[u8]) -> bool {
    String::from_utf8_lossy(license)
        .split("GNU GENERAL PUBLIC LICENSE")
        .skip(1)
        .any(|rest| {
            rest.starts_with(char::is_whitespace) && rest.trim_start().starts_with("Version 2")
        })
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn same_names(platform: Platform, manifest: &[String], binary: &[String]) -> bool {
    let manifest = binary::sorted_unique(platform, manifest.to_vec());
    if platform != Platform::Windows {
        return manifest == binary;
    }
    manifest.len() == binary.len()
        && manifest
            .iter()
            .zip(binary)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

#[test]
fn only_windows_folds_import_names() {
    let mixed = ["Lib.so".to_owned(), "lib.so".to_owned()];
    assert!(!same_names(Platform::Linux, &mixed, &mixed[..1]));
    assert!(!same_names(Platform::Linux, &mixed[1..], &mixed[..1]));
    assert!(!same_names(Platform::MacArm, &mixed[1..], &mixed[..1]));
    assert!(same_names(Platform::Windows, &mixed[1..], &mixed[..1]));
}

/// Compares `2026-12-26T07:26:30Z` with `20261226T072630454Z`.
fn same_second(created_utc: &str, timestamp: &str) -> bool {
    let digits = |text: &str| {
        text.chars()
            .filter(char::is_ascii_digit)
            .take(14)
            .collect::<String>()
    };
    digits(created_utc) == digits(timestamp)
}
