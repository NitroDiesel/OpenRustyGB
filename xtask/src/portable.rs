//! Portable development packages. See `packaging/windows/README.md`.
//!
//! Packaging never runs the program, uses new output directories only, and
//! keeps a `.partial` suffix until the finished zip passes verification.

mod binary;
mod manifest;
mod provenance;
#[cfg(test)]
mod tests;
mod verify;

use std::error::Error;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

use binary::BinaryInfo;
use manifest::{Dependencies, Executable, Manifest, Package, PackagedFile, Source};

pub const USAGE: &str = "cargo xtask portable [--exe <path>] [--allow-stale-exe]\n       cargo xtask verify-portable <package.zip>";

const MIB: u64 = 1024 * 1024;
const MAX_EXE_BYTES: u64 = 256 * MIB;
const MAX_TEXT_BYTES: u64 = 4 * MIB;
const LICENSE_NAME: &str = "LICENSE.txt";
const MANIFEST_NAME: &str = "MANIFEST.json";
const WARNING_NAME: &str = "WARNING.txt";
const LICENSE: &[u8] = include_bytes!("../../LICENSE");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Windows,
    Linux,
    MacArm,
    MacIntel,
}

impl Platform {
    const ALL: [Self; 4] = [Self::Windows, Self::Linux, Self::MacArm, Self::MacIntel];

    /// Operating system and architecture, as used in package names.
    const fn key(self) -> &'static str {
        match self {
            Self::Windows => "windows-x64",
            Self::Linux => "linux-x64",
            Self::MacArm => "macos-arm64",
            Self::MacIntel => "macos-x64",
        }
    }

    const fn triple(self) -> &'static str {
        match self {
            Self::Windows => "x86_64-pc-windows-msvc",
            Self::Linux => "x86_64-unknown-linux-gnu",
            Self::MacArm => "aarch64-apple-darwin",
            Self::MacIntel => "x86_64-apple-darwin",
        }
    }

    /// File name of the executable that Cargo builds.
    const fn exe_name(self) -> &'static str {
        match self {
            Self::Windows => "openrustygb.exe",
            Self::Linux | Self::MacArm | Self::MacIntel => "openrustygb",
        }
    }

    /// Path of the executable inside the package.
    const fn exe_path(self) -> &'static str {
        match self {
            Self::Windows | Self::Linux => self.exe_name(),
            Self::MacArm | Self::MacIntel => "OpenRustyGB.app/Contents/MacOS/openrustygb",
        }
    }

    /// Path of the file that makes the desktop window open: a script, or the
    /// app bundle's `Info.plist`.
    const fn launcher_path(self) -> &'static str {
        match self {
            Self::Windows => "OpenRustyGB-GUI.cmd",
            Self::Linux => "openrustygb-gui.sh",
            Self::MacArm | Self::MacIntel => "OpenRustyGB.app/Contents/Info.plist",
        }
    }

    fn warning(self) -> String {
        self.with_line_endings(match self {
            Self::Windows => include_str!("../../packaging/windows/portable/WARNING.txt"),
            Self::Linux => include_str!("../templates/linux/WARNING.txt"),
            Self::MacArm | Self::MacIntel => include_str!("../templates/macos/WARNING.txt"),
        })
    }

    /// cmd.exe needs CRLF and sh needs LF, whatever the checkout uses.
    fn with_line_endings(self, text: &str) -> String {
        let text = text.replace("\r\n", "\n");
        match self {
            Self::Windows => text.replace('\n', "\r\n"),
            Self::Linux | Self::MacArm | Self::MacIntel => text,
        }
    }

    const fn files(self) -> [&'static str; 5] {
        [
            LICENSE_NAME,
            MANIFEST_NAME,
            self.exe_path(),
            self.launcher_path(),
            WARNING_NAME,
        ]
    }

    fn is_executable(self, path: &str) -> bool {
        path == self.exe_path()
            || (path == self.launcher_path() && matches!(self, Self::Windows | Self::Linux))
    }
}

/// Returns the exact bytes expected at `Platform::launcher_path`.
fn launcher(binary: &BinaryInfo, version: &str) -> String {
    let platform = binary.platform;
    platform.with_line_endings(&match platform {
        Platform::Windows => {
            include_str!("../../packaging/windows/portable/OpenRustyGB-GUI.cmd").to_owned()
        }
        Platform::Linux => include_str!("../templates/linux/openrustygb-gui.sh").to_owned(),
        Platform::MacArm | Platform::MacIntel => {
            // Bundle versions hold numbers only, so leave out any suffix.
            let numbers = version.split(['-', '+']).next().unwrap_or(version);
            include_str!("../templates/macos/Info.plist")
                .replace("@VERSION@", numbers)
                .replace("@MINIMUM_OS@", &binary.minimum_os)
        }
    })
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    exe: Option<PathBuf>,
    allow_stale: bool,
}

impl Options {
    fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self::default();
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--exe" if options.exe.is_none() => {
                    let path = arguments
                        .next()
                        .filter(|path| !path.is_empty() && !path.starts_with("--"))
                        .ok_or("--exe needs a path")?;
                    options.exe = Some(PathBuf::from(path));
                }
                "--allow-stale-exe" => options.allow_stale = true,
                _ => return Err(format!("unexpected argument: {argument}\nusage: {USAGE}")),
            }
        }
        Ok(options)
    }
}

/// Everything known about the executable before staging starts.
struct Input {
    exe: Vec<u8>,
    exe_modified: SystemTime,
    built_from: String,
    newer_source_files: usize,
    binary: BinaryInfo,
    source: Source,
    packages: Vec<Package>,
    created: SystemTime,
}

pub fn package(root: &Path, arguments: &[String]) -> Result<(), Box<dyn Error>> {
    let input = collect(root, &Options::parse(arguments)?)?;
    let (zip_path, verified) = write_package(&input, &root.join("target").join("portable"))?;

    println!("Zip: {}", zip_path.display());
    println!("Zip SHA-256: {}", verified.sha256);
    println!("Executable SHA-256: {}", sha256(&input.exe));
    println!("Imported libraries: {}", input.binary.imports.join(", "));
    println!("Rust packages: {}", input.packages.len());
    println!("Verified: {} files", verified.files);
    Ok(())
}

pub fn verify(arguments: &[String]) -> Result<(), Box<dyn Error>> {
    let [zip_path] = arguments else {
        return Err(format!("usage: {USAGE}").into());
    };
    let verified = verify::verify(Path::new(zip_path))?;
    println!("Zip: {zip_path}");
    println!("Zip SHA-256: {}", verified.sha256);
    println!("Verified: {} files", verified.files);
    Ok(())
}

fn collect(root: &Path, options: &Options) -> Result<Input, Box<dyn Error>> {
    let (exe_path, build_started) = if let Some(path) = &options.exe {
        (path.clone(), None)
    } else {
        if !cfg!(any(
            target_os = "macos",
            all(
                target_arch = "x86_64",
                any(target_os = "windows", target_os = "linux")
            )
        )) {
            return Err("portable packages support Windows x64, Linux x64 and macOS only. Pass --exe to package a program built for one of them".into());
        }
        let started = SystemTime::now();
        (provenance::build(root)?, Some(started))
    };
    let exe_path = fs::canonicalize(&exe_path)
        .map_err(|error| format!("cannot find executable {}: {error}", exe_path.display()))?;

    // The package uses this one snapshot, even if the file changes later.
    let file = File::open(&exe_path)?;
    let exe_modified = file.metadata()?.modified()?;
    let exe = read_bounded(file, MAX_EXE_BYTES, "executable")?;
    let binary =
        binary::inspect(&exe).map_err(|error| format!("{}: {error}", exe_path.display()))?;
    let exe_name = binary.platform.exe_name();
    if exe_path.file_name().is_none_or(|name| name != exe_name) {
        return Err(format!("expected a file named {exe_name}: {}", exe_path.display()).into());
    }

    // Cargo leaves an up-to-date executable alone, so after a build only edits
    // made since the build started count as newer.
    let built = build_started.unwrap_or(exe_modified);
    let newer = provenance::newer_sources(root, &exe_path, built, options.allow_stale)?;
    if let Some(newest) = newer.first() {
        let message = format!(
            "{} source file(s) are newer than the executable, such as {}",
            newer.len(),
            newest.display()
        );
        if !options.allow_stale {
            return Err(format!("{message}. Rebuild, or pass --allow-stale-exe").into());
        }
        eprintln!("warning: {message}");
    }

    let (commit, uncommitted_changes) = provenance::revision(root)?;
    Ok(Input {
        built_from: relative_source(root, &exe_path)?,
        exe,
        exe_modified,
        newer_source_files: newer.len(),
        source: Source {
            commit,
            uncommitted_changes,
            cargo_lock_sha256: sha256(&fs::read(root.join("Cargo.lock"))?),
        },
        packages: provenance::packages(root, binary.platform.triple())?,
        binary,
        created: SystemTime::now(),
    })
}

/// Leaves out paths beyond the repository, which can contain a user name.
fn relative_source(root: &Path, exe: &Path) -> Result<String, Box<dyn Error>> {
    Ok(exe.strip_prefix(fs::canonicalize(root)?).map_or_else(
        |_| "outside the repository".to_owned(),
        |path| path.to_string_lossy().replace('\\', "/"),
    ))
}

fn write_package(
    input: &Input,
    portable_root: &Path,
) -> Result<(PathBuf, verify::Verified), Box<dyn Error>> {
    let mut apps = input
        .packages
        .iter()
        .filter(|package| package.name == "openrustygb");
    let (Some(app), None) = (apps.next(), apps.next()) else {
        return Err("cargo tree did not return one openrustygb package".into());
    };
    let created = Utc::from_system(input.created)?;
    let name = format!(
        "openrustygb-{}-dev-{}-{}-{}",
        app.version,
        input.binary.platform.key(),
        created.compact(),
        &sha256(&input.exe)[..8]
    );
    let finished = portable_root.join(&name);
    let partial = portable_root.join(format!("{name}.partial"));
    if finished.exists() {
        return Err(format!("output already exists: {}", finished.display()).into());
    }
    fs::create_dir_all(portable_root)?;
    // Fails if the directory exists, so earlier output is never reused.
    fs::create_dir(&partial)
        .map_err(|error| format!("cannot create {}: {error}", partial.display()))?;

    let result = stage(input, &app.version, &created, &partial, &name).and_then(|verified| {
        fs::rename(&partial, &finished)?;
        Ok((finished.join(format!("{name}.zip")), verified))
    });
    if result.is_err() {
        eprintln!(
            "warning: packaging failed. Incomplete output was left in {}",
            partial.display()
        );
    }
    result
}

/// Writes the unpacked files, zip and checksum, then verifies the zip.
fn stage(
    input: &Input,
    version: &str,
    created: &Utc,
    partial: &Path,
    name: &str,
) -> Result<verify::Verified, Box<dyn Error>> {
    let platform = input.binary.platform;
    let launcher = launcher(&input.binary, version);
    let warning = platform.warning();
    let mut files: Vec<(&str, &[u8])> = vec![
        (LICENSE_NAME, LICENSE),
        (platform.exe_path(), &input.exe),
        (platform.launcher_path(), launcher.as_bytes()),
        (WARNING_NAME, warning.as_bytes()),
    ];
    let mut manifest = serde_json::to_vec_pretty(&manifest(input, version, created, &files)?)?;
    manifest.push(b'\n');
    files.push((MANIFEST_NAME, &manifest));

    let unpacked = partial.join(name);
    fs::create_dir(&unpacked)?;
    let zip_path = partial.join(format!("{name}.zip"));
    let mut zip = ZipWriter::new(BufWriter::new(create_new(&zip_path)?));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        // Unix entries keep file modes, even when packaging on Windows.
        .system(System::Unix)
        .last_modified_time(created.zip_time()?);
    for (path, bytes) in files {
        let mode = if platform.is_executable(path) {
            0o755
        } else {
            0o644
        };
        let unpacked_path = unpacked.join(path);
        if let Some(directory) = unpacked_path.parent() {
            fs::create_dir_all(directory)?;
        }
        let mut file = create_new(&unpacked_path)?;
        file.write_all(bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            file.set_permissions(fs::Permissions::from_mode(mode))?;
        }
        zip.start_file(format!("{name}/{path}"), options.unix_permissions(mode))?;
        zip.write_all(bytes)?;
    }
    drop(zip.finish()?.into_inner()?);

    let zip_hash = hash_reader(&mut File::open(&zip_path)?)?;
    create_new(&sidecar_path(&zip_path))?
        .write_all(format!("{zip_hash}  {name}.zip\n").as_bytes())?;
    verify::verify(&zip_path)
}

fn manifest(
    input: &Input,
    version: &str,
    created: &Utc,
    files: &[(&str, &[u8])],
) -> Result<Manifest, Box<dyn Error>> {
    let platform = input.binary.platform;
    let native_code = if input
        .packages
        .iter()
        .any(|package| package.name == "libusb1-sys")
    {
        "Includes libusb1-sys, which can statically link its vendored C libusb (LGPL-2.1-or-later). Linkage is unaudited."
    } else {
        "libusb1-sys is not in the dependency tree. Other native linkage is unaudited."
    };
    let warning =
        "Experimental development build for local testing. Not a release. Do not redistribute.";
    let basis = "cargo tree, normal edges and default features, from the working tree when packaged. Not extracted from the executable. Includes procedural macros, omits build dependencies.";
    let files = files
        .iter()
        .map(|(path, bytes)| {
            Ok(PackagedFile {
                path: (*path).to_owned(),
                bytes: u64::try_from(bytes.len())?,
                sha256: sha256(bytes),
            })
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    Ok(Manifest {
        schema: 1,
        name: "openrustygb".to_owned(),
        version: version.to_owned(),
        channel: "local-development".to_owned(),
        release: false,
        warning: warning.to_owned(),
        license: "GPL-2.0-only".to_owned(),
        target: platform.triple().to_owned(),
        created_utc: created.iso(),
        source: input.source.clone(),
        executable: Executable {
            path: platform.exe_path().to_owned(),
            built_from: input.built_from.clone(),
            last_write_utc: Utc::from_system(input.exe_modified)?.iso(),
            sha256: sha256(&input.exe),
            newer_source_files: input.newer_source_files,
            imported_dlls: input.binary.imports.clone(),
            delay_loaded_dlls: input.binary.delay_imports.clone(),
        },
        dependencies: Dependencies {
            basis: basis.to_owned(),
            native_code: native_code.to_owned(),
            packages: input.packages.clone(),
        },
        files,
    })
}

fn create_new(path: &Path) -> Result<File, Box<dyn Error>> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()).into())
}

fn sidecar_path(zip_path: &Path) -> PathBuf {
    let mut path = zip_path.as_os_str().to_owned();
    path.push(".sha256");
    PathBuf::from(path)
}

/// Stops at the limit whatever size the file or archive header claims.
fn read_bounded(reader: impl Read, limit: u64, what: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {what}: {error}"))?;
    if u64::try_from(bytes.len())? > limit {
        return Err(format!("{what} is larger than {limit} bytes").into());
    }
    Ok(bytes)
}

fn hash_reader(reader: &mut impl Read) -> Result<String, Box<dyn Error>> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String cannot fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

struct Utc {
    year: u64,
    month: u64,
    day: u64,
    hour: u64,
    minute: u64,
    second: u64,
    millisecond: u32,
}

impl Utc {
    fn from_system(time: SystemTime) -> Result<Self, Box<dyn Error>> {
        let elapsed = time.duration_since(UNIX_EPOCH)?;
        let seconds = elapsed.as_secs();
        // Gregorian date from a day count, with years starting on 1 March.
        let days = seconds / 86_400 + 719_468;
        let era = days / 146_097;
        let day_of_era = days % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        Ok(Self {
            year: era * 400 + year_of_era + u64::from(month <= 2),
            month,
            day: day_of_year - (153 * shifted_month + 2) / 5 + 1,
            hour: seconds / 3_600 % 24,
            minute: seconds / 60 % 60,
            second: seconds % 60,
            millisecond: elapsed.subsec_millis(),
        })
    }

    fn iso(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    fn compact(&self) -> String {
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}{:03}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second, self.millisecond
        )
    }

    fn zip_time(&self) -> Result<DateTime, Box<dyn Error>> {
        Ok(DateTime::from_date_and_time(
            self.year.try_into()?,
            self.month.try_into()?,
            self.day.try_into()?,
            self.hour.try_into()?,
            self.minute.try_into()?,
            self.second.try_into()?,
        )?)
    }
}
