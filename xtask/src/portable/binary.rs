//! Reads executable headers. Nothing here loads or starts the program.

use std::error::Error;

use object::read::elf::{ElfFile64, ProgramHeader};
use object::read::macho::MachOFile64;
use object::read::pe::PeFile64;
use object::{Architecture, Endianness, FileKind, LittleEndian, Object, ObjectKind, elf, macho};

use super::Platform;

const GLIBC_LOADER: &[u8] = b"/lib64/ld-linux-x86-64.so.2";
const MACOS_LOADER: &[u8] = b"/usr/lib/dyld";

#[derive(Debug)]
pub struct BinaryInfo {
    pub platform: Platform,
    pub imports: Vec<String>,
    pub delay_imports: Vec<String>,
    /// Oldest supported macOS version, such as `11.0.0`. Empty elsewhere.
    pub minimum_os: String,
}

impl BinaryInfo {
    /// Check direct and delay-loaded imports. Runtime symbol lookups aren't
    /// recorded in these tables.
    pub fn check_imports(&self) -> Result<(), Box<dyn Error>> {
        let mut unknown = Vec::new();
        for library in self.imports.iter().chain(&self.delay_imports) {
            let allowed = match self.platform {
                Platform::Windows => include_str!("windows-imports.txt")
                    .lines()
                    .any(|s| s.eq_ignore_ascii_case(library)),
                Platform::Linux => include_str!("linux-imports.txt")
                    .lines()
                    .any(|s| s == library),
                Platform::MacArm | Platform::MacIntel => is_system_library(library),
            };
            if !allowed {
                unknown.push(library.as_str());
            }
        }
        if unknown.is_empty() {
            Ok(())
        } else {
            Err(format!("unreviewed native library imports: {}", unknown.join(", ")).into())
        }
    }
}

pub fn inspect(bytes: &[u8]) -> Result<BinaryInfo, Box<dyn Error>> {
    match FileKind::parse(bytes) {
        Ok(FileKind::Pe64) => inspect_pe(bytes),
        Ok(FileKind::Elf64) => inspect_elf(bytes),
        Ok(FileKind::MachO64) => inspect_macho(bytes),
        Ok(FileKind::MachOFat32 | FileKind::MachOFat64) => {
            Err("universal macOS programs are not supported. Package each architecture".into())
        }
        _ => Err("not a Windows x64, Linux x64 or 64-bit macOS program".into()),
    }
}

fn inspect_pe(bytes: &[u8]) -> Result<BinaryInfo, Box<dyn Error>> {
    let file = PeFile64::parse(bytes)?;
    if file.architecture() != Architecture::X86_64 || file.kind() != ObjectKind::Executable {
        return Err("not a Windows x64 program".into());
    }
    let mut imports = Vec::new();
    if let Some(table) = file.import_table()? {
        let mut descriptors = table.descriptors()?;
        while let Some(descriptor) = descriptors.next()? {
            imports.push(library_name(
                table.name(descriptor.name.get(LittleEndian))?,
            )?);
        }
    }
    let mut delay_imports = Vec::new();
    if let Some(table) = file.delay_load_import_table()? {
        let mut descriptors = table.descriptors()?;
        while let Some(descriptor) = descriptors.next()? {
            let address = descriptor.dll_name_rva.get(LittleEndian);
            delay_imports.push(library_name(table.name(address)?)?);
        }
    }
    Ok(BinaryInfo {
        platform: Platform::Windows,
        imports: sorted_unique(Platform::Windows, imports),
        delay_imports: sorted_unique(Platform::Windows, delay_imports),
        minimum_os: String::new(),
    })
}

fn inspect_elf(bytes: &[u8]) -> Result<BinaryInfo, Box<dyn Error>> {
    let file = ElfFile64::<Endianness>::parse(bytes)?;
    // Position-independent programs have the same type as shared libraries.
    if file.architecture() != Architecture::X86_64
        || !matches!(file.kind(), ObjectKind::Executable | ObjectKind::Dynamic)
    {
        return Err("not a Linux x64 program".into());
    }
    let mut loader = None;
    for header in file.elf_program_headers() {
        if let Some(path) = header.interpreter(file.endian(), bytes)? {
            loader = Some(path);
        }
    }
    if loader != Some(GLIBC_LOADER) {
        return Err("not a Linux x64 program that uses the standard glibc loader".into());
    }
    let table = file.elf_dynamic_table()?;
    let mut imports = Vec::new();
    for entry in &table {
        if entry.tag == elf::DT_NEEDED {
            imports.push(library_name(table.string(entry)?)?);
        }
    }
    Ok(BinaryInfo {
        platform: Platform::Linux,
        imports: sorted_unique(Platform::Linux, imports),
        delay_imports: Vec::new(),
        minimum_os: String::new(),
    })
}

fn inspect_macho(bytes: &[u8]) -> Result<BinaryInfo, Box<dyn Error>> {
    let file = MachOFile64::<Endianness>::parse(bytes)?;
    let endian = file.endian();
    let header = file.macho_header();
    let subtype = header.cpusubtype.get(endian).id();
    // This leaves out arm64e and x86_64h, which not every Mac can run.
    let platform = match header.cputype.get(endian) {
        macho::CPU_TYPE_ARM64 if subtype == macho::CPU_SUBTYPE_ARM64_ALL => Platform::MacArm,
        macho::CPU_TYPE_X86_64 if subtype == macho::CPU_SUBTYPE_X86_64_ALL => Platform::MacIntel,
        _ => return Err("not a macOS arm64 or x64 program".into()),
    };
    if header.filetype.get(endian) != macho::MH_EXECUTE {
        return Err("not a macOS program".into());
    }

    let mut imports = Vec::new();
    let mut delay_imports = Vec::new();
    let mut minimum_versions = Vec::new();
    let mut loader = None;
    let mut has_entry_point = false;
    let mut has_signature = false;
    let mut commands = file.macho_load_commands()?;
    while let Some(command) = commands.next()? {
        if let Some(library) = command.dylib()? {
            let name = library_name(command.string(endian, library.dylib.name)?)?;
            if !is_system_library(&name) {
                return Err(
                    format!("imports a library that macOS does not include: {name}").into(),
                );
            }
            if command.cmd() == macho::LC_LAZY_LOAD_DYLIB {
                delay_imports.push(name);
            } else {
                imports.push(name);
            }
        } else if let Some((build, _)) = command.build_version(endian)? {
            if build.platform.get(endian) != macho::PLATFORM_MACOS {
                return Err("built for an Apple platform other than macOS".into());
            }
            minimum_versions.push(build.minos.get(endian));
        } else {
            match command.cmd() {
                // Linkers use this older command for old deployment targets.
                macho::LC_VERSION_MIN_MACOSX => {
                    let minimum: &macho::VersionMinCommand<Endianness> = command.data()?;
                    minimum_versions.push(minimum.version.get(endian));
                }
                macho::LC_LOAD_DYLINKER => {
                    let dylinker: &macho::DylinkerCommand<Endianness> = command.data()?;
                    loader = Some(command.string(endian, dylinker.name)?);
                }
                macho::LC_MAIN => has_entry_point = true,
                macho::LC_CODE_SIGNATURE => has_signature = true,
                _ => {}
            }
        }
    }
    if loader != Some(MACOS_LOADER) || !has_entry_point {
        return Err("not a macOS program that uses the standard loader".into());
    }
    let [minimum] = minimum_versions[..] else {
        return Err("the program does not state one minimum macOS version".into());
    };
    // Apple silicon refuses to run unsigned code. Linkers add an ad hoc signature.
    if platform == Platform::MacArm && !has_signature {
        return Err("the macOS arm64 program has no code signature, not even an ad hoc one".into());
    }
    Ok(BinaryInfo {
        platform,
        imports: sorted_unique(platform, imports),
        delay_imports: sorted_unique(platform, delay_imports),
        minimum_os: minimum.to_string(),
    })
}

fn is_system_library(path: &str) -> bool {
    (path.starts_with("/usr/lib/") || path.starts_with("/System/Library/"))
        && !path.split('/').any(|part| part == "..")
}

fn library_name(name: &[u8]) -> Result<String, Box<dyn Error>> {
    if name.is_empty() || !name.iter().all(u8::is_ascii_graphic) {
        return Err("malformed import table".into());
    }
    Ok(String::from_utf8(name.to_vec())?)
}

/// Only Windows library names are case insensitive.
pub fn sorted_unique(platform: Platform, mut names: Vec<String>) -> Vec<String> {
    if platform == Platform::Windows {
        names.sort_by_key(|name| name.to_ascii_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    } else {
        names.sort_unstable();
        names.dedup();
    }
    names
}
