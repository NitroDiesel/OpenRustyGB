//! `MANIFEST.json`, schema 1. Field names match the PowerShell packager.

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    pub name: String,
    pub version: String,
    pub channel: String,
    pub release: bool,
    pub warning: String,
    pub license: String,
    pub target: String,
    pub created_utc: String,
    pub source: Source,
    pub executable: Executable,
    pub dependencies: Dependencies,
    pub files: Vec<PackagedFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub commit: String,
    pub uncommitted_changes: bool,
    pub cargo_lock_sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Executable {
    pub path: String,
    pub built_from: String,
    pub last_write_utc: String,
    pub sha256: String,
    pub newer_source_files: usize,
    /// Shared libraries on Linux and macOS.
    pub imported_dlls: Vec<String>,
    pub delay_loaded_dlls: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependencies {
    pub basis: String,
    pub native_code: String,
    pub packages: Vec<Package>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub license: String,
    pub workspace: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PackagedFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}
