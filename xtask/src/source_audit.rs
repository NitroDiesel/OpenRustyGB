//! Rejects C-family code, native build descriptions and prebuilt native files.
//!
//! Names decide most cases. File headers catch renamed binaries, so an
//! arbitrary `.bin` fixture passes unless it really is an executable, library
//! or object. Cargo output is skipped, except for files Git tracks inside it.
//! COFF objects have no distinctive signature and are found by extension only.

use std::error::Error;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;

const HEAD_BYTES: u64 = 8 * 1024;
const LISTED_FINDINGS: usize = 25;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Source,
    Build,
    Binary,
}

type Match = (Kind, &'static str);

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Finding {
    kind: Kind,
    path: PathBuf,
    reason: &'static str,
}

#[derive(Debug, Default)]
struct Audit {
    findings: Vec<Finding>,
    /// Cargo output directories, relative to the root.
    skipped: Vec<PathBuf>,
    /// False for a source archive, which has no index to consult.
    checked_index: bool,
}

pub fn run(root: &Path, require_rust_only: bool) -> Result<(), Box<dyn Error>> {
    let audit = audit(root)?;
    let count = |kind| audit.findings.iter().filter(|f| f.kind == kind).count();
    println!(
        "C/C++/Objective-C and assembly source and header files: {}",
        count(Kind::Source)
    );
    println!(
        "Native or Qt build-description files: {}",
        count(Kind::Build)
    );
    println!(
        "Prebuilt native libraries, objects and executables: {}",
        count(Kind::Binary)
    );
    if !audit.checked_index && !audit.skipped.is_empty() {
        println!("No Git checkout here. These Cargo output directories were not inspected:");
        for path in &audit.skipped {
            println!("  {}", display(path));
        }
    }
    if audit.findings.is_empty() {
        println!("Rust-only source-tree gate: PASS");
        return Ok(());
    }

    println!("Rust-only source-tree gate: BLOCKED");
    for finding in audit.findings.iter().take(LISTED_FINDINGS) {
        println!("  {}: {}", display(&finding.path), finding.reason);
    }
    let hidden = audit.findings.len().saturating_sub(LISTED_FINDINGS);
    if hidden > 0 {
        println!("  and {hidden} more");
    }
    if require_rust_only {
        return Err(format!(
            "{} native file(s) remain in the source tree, starting with {}; release is forbidden",
            audit.findings.len(),
            display(&audit.findings[0].path)
        )
        .into());
    }
    Ok(())
}

fn display(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn audit(root: &Path) -> Result<Audit, Box<dyn Error>> {
    let mut audit = Audit::default();
    walk(root, Path::new(""), &mut audit)?;
    // A `.git` file marks a linked worktree. Requiring it here keeps an archive
    // unpacked inside some other repository from reading that repository's index.
    if root.join(".git").exists() {
        audit.checked_index = true;
        if !audit.skipped.is_empty() {
            for path in tracked_files(root)? {
                if audit
                    .skipped
                    .iter()
                    .any(|skipped| path.starts_with(skipped))
                {
                    inspect(root, path, &mut audit)?;
                }
            }
        }
    }
    audit.findings.sort();
    Ok(audit)
}

fn walk(root: &Path, relative: &Path, audit: &mut Audit) -> Result<(), Box<dyn Error>> {
    let directory = root.join(relative);
    let entries =
        fs::read_dir(&directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        // Links are not directories here, so the walk cannot leave the tree.
        if !entry.file_type()?.is_dir() {
            inspect(root, path, audit)?;
        } else if entry.file_name() == ".git" {
        } else if is_cargo_output(&entry.path()) {
            audit.skipped.push(path);
        } else {
            walk(root, &path, audit)?;
        }
    }
    Ok(())
}

/// Recognizes Cargo's tag, which also covers a custom `CARGO_TARGET_DIR`, and
/// an untagged `target` beside a manifest. Other `target` directories, such as
/// a Rust module, are ordinary source.
fn is_cargo_output(directory: &Path) -> bool {
    let tagged = fs::read_to_string(directory.join("CACHEDIR.TAG"))
        .is_ok_and(|tag| tag.starts_with("Signature: ") && tag.contains("created by cargo"));
    tagged
        || (directory.file_name().is_some_and(|name| name == "target")
            && directory.with_file_name("Cargo.toml").is_file())
}

fn tracked_files(root: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--cached"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .map_err(|error| format!("cannot run git to list tracked files: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git could not list tracked files: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(path_from_git)
        .collect()
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps)] // Other platforms can fail.
fn path_from_git(name: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
    use std::os::unix::ffi::OsStrExt;
    Ok(std::ffi::OsStr::from_bytes(name).into())
}

#[cfg(not(unix))]
fn path_from_git(name: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
    Ok(std::str::from_utf8(name)?.into())
}

fn inspect(root: &Path, path: PathBuf, audit: &mut Audit) -> Result<(), Box<dyn Error>> {
    let full = root.join(&path);
    let result = match fs::symlink_metadata(&full) {
        // Judge a link by both names instead of reading outside the tree.
        Ok(metadata) if metadata.is_symlink() => fs::read_link(&full)
            .map(|target| classify_name(&path).or_else(|| classify_name(&target))),
        Ok(metadata) if metadata.is_file() => match classify_name(&path) {
            Some(found) => Ok(Some(found)),
            None => classify_content(&full),
        },
        Ok(_) => Ok(None),
        Err(error) => Err(error),
    };
    match result {
        Ok(Some((kind, reason))) => audit.findings.push(Finding { kind, path, reason }),
        Ok(None) => {}
        // Tracked, but deleted from the working tree.
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", full.display()).into()),
    }
    Ok(())
}

/// Lowercased, and lossy so that an undecodable name cannot hide its extension.
fn lowercase_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

fn extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => extension,
        _ => "",
    }
}

fn classify_name(path: &Path) -> Option<Match> {
    let name = lowercase_name(path);
    // `config.h.in` and `Makefile.in` are templates for the name they precede.
    let name = name.strip_suffix(".in").unwrap_or(&name);
    if is_build_file(name) {
        return Some((Kind::Build, "native or Qt build description"));
    }
    if is_versioned_shared_object(name) {
        return Some((Kind::Binary, "native shared library"));
    }
    let found = match extension(name) {
        "c" | "cc" | "cp" | "cpp" | "cxx" | "c++" | "i" | "ii" | "ixx" | "cppm" | "ccm"
        | "cxxm" | "c++m" | "mpp" | "ino" => (Kind::Source, "C or C++ source"),
        "h" | "hh" | "hp" | "hpp" | "hxx" | "h++" | "ipp" | "inl" | "tcc" | "tpp" | "txx"
        | "modulemap" | "moc" => (Kind::Source, "C or C++ header"),
        "m" | "mm" | "mi" | "mii" => (Kind::Source, "Objective-C source"),
        "cu" | "cuh" | "cl" => (Kind::Source, "CUDA or OpenCL C source"),
        "s" | "sx" | "asm" | "nasm" => (Kind::Source, "assembly source"),
        "a" | "lib" | "la" | "tbd" => (Kind::Binary, "native library"),
        "so" | "dylib" | "dll" | "ocx" | "pyd" => (Kind::Binary, "native shared library"),
        "o" | "lo" | "ko" => (Kind::Binary, "native object"),
        "exe" | "sys" => (Kind::Binary, "native executable"),
        "pch" | "gch" => (Kind::Binary, "precompiled C or C++ header"),
        _ => return None,
    };
    Some(found)
}

fn is_versioned_shared_object(name: &str) -> bool {
    name.split_once(".so.").is_some_and(|(stem, version)| {
        !stem.is_empty()
            && version
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

fn is_build_file(name: &str) -> bool {
    matches!(
        name,
        "cmakelists.txt"
            | "cmakecache.txt"
            | "cmakepresets.json"
            | "cmakeuserpresets.json"
            | "makefile"
            | "gnumakefile"
            | "bsdmakefile"
            | "configure"
            | "meson.build"
            | "meson.options"
            | "meson_options.txt"
            | "sconstruct"
            | "sconscript"
            | "wscript"
            | "conanfile.txt"
            | "conanfile.py"
            | "vcpkg.json"
            | "vcpkg-configuration.json"
            | "android.bp"
            | "compile_commands.json"
            | "compile_flags.txt"
            | "cbindgen.toml"
            | "qmldir"
            | ".clang-format"
            | ".clang-tidy"
            | ".clangd"
            | ".qmake.conf"
    ) || name.ends_with(".vcxproj.filters")
        || name.ends_with(".pro.user")
        || matches!(
            extension(name),
            "cmake"
                | "pro"
                | "pri"
                | "prf"
                | "prl"
                | "qbs"
                | "qrc"
                | "ui"
                | "qml"
                | "qmltypes"
                | "qss"
                | "qm"
                | "mk"
                | "mak"
                | "am"
                | "ac"
                | "m4"
                | "ninja"
                | "gyp"
                | "gypi"
                | "gn"
                | "gni"
                | "pc"
                | "sln"
                | "slnx"
                | "vcproj"
                | "vcxproj"
                | "vcxitems"
                | "dsp"
                | "dsw"
                | "cbp"
                | "pbxproj"
                | "xcconfig"
                | "xcworkspacedata"
        )
}

fn classify_content(path: &Path) -> std::io::Result<Option<Match>> {
    let mut file = File::open(path)?;
    let mut head = Vec::new();
    file.by_ref().take(HEAD_BYTES).read_to_end(&mut head)?;
    if let Some(reason) = binary_signature(&head) {
        return Ok(Some((Kind::Binary, reason)));
    }
    if is_portable_executable(&mut file, &head)? {
        return Ok(Some((Kind::Binary, "Windows executable or library (PE)")));
    }
    let name = lowercase_name(path);
    Ok(match extension(&name) {
        // Wavefront models share this extension, but they are text.
        "obj" if head.contains(&0) => Some((Kind::Binary, "native object")),
        // TypeScript shares this extension.
        "ts" if contains(&head, b"<!DOCTYPE TS") => Some((Kind::Build, "Qt translation source")),
        // Qt and the C++ standard library ship headers without an extension.
        "" | "inc" | "def" if has_c_directive(&head) => {
            Some((Kind::Source, "C or C++ preprocessor directives"))
        }
        _ => None,
    })
}

fn binary_signature(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x7fELF") {
        return Some("ELF executable, library or object");
    }
    if head.starts_with(b"!<arch>\n") || head.starts_with(b"!<thin>\n") {
        return Some("static library archive");
    }
    if head.starts_with(b"BC\xc0\xde") {
        return Some("LLVM bitcode");
    }
    if head.starts_with(b"Microsoft C/C++ MSF 7.00") {
        return Some("native debug database (PDB)");
    }
    let (magic, rest) = head.split_first_chunk::<4>()?;
    let mach_o = match u32::from_be_bytes(*magic) {
        0xfeed_face | 0xfeed_facf | 0xcefa_edfe | 0xcffa_edfe => true,
        // Java classes share the first value. Their version field, which sits
        // where a universal binary counts architectures, starts at 45.
        0xcafe_babe | 0xcafe_babf => rest
            .first_chunk::<4>()
            .is_some_and(|count| (1..45).contains(&u32::from_be_bytes(*count))),
        _ => false,
    };
    mach_o.then_some("Mach-O executable, library or object")
}

/// `MZ` alone is too common in arbitrary data, so follow it to the PE header.
fn is_portable_executable(file: &mut File, head: &[u8]) -> std::io::Result<bool> {
    if !head.starts_with(b"MZ") {
        return Ok(false);
    }
    let Some(offset) = head.get(0x3c..).and_then(|rest| rest.first_chunk::<4>()) else {
        return Ok(false);
    };
    file.seek(SeekFrom::Start(u32::from_le_bytes(*offset).into()))?;
    let mut signature = Vec::new();
    file.take(4).read_to_end(&mut signature)?;
    Ok(signature == b"PE\0\0")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn has_c_directive(head: &[u8]) -> bool {
    String::from_utf8_lossy(head).lines().any(|line| {
        let Some(directive) = line.trim_start().strip_prefix('#').map(str::trim_start) else {
            return false;
        };
        directive
            .strip_prefix("include")
            .is_some_and(|rest| rest.trim_start().starts_with(['<', '"']))
            || directive.trim_end() == "pragma once"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARGO_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n\
        # This file is a cache directory tag created by cargo.\n";

    fn write(root: &Path, path: &str, contents: impl AsRef<[u8]>) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn found(root: &Path) -> Vec<(Kind, String)> {
        audit(root)
            .unwrap()
            .findings
            .iter()
            .map(|finding| (finding.kind, display(&finding.path)))
            .collect()
    }

    fn git(root: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(arguments)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    fn pe(offset: u32) -> Vec<u8> {
        let mut bytes = vec![0; offset as usize];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&offset.to_le_bytes());
        bytes.extend(b"PE\0\0");
        bytes
    }

    #[test]
    fn names_cover_sources_build_files_and_binaries() {
        for (kind, names) in [
            (
                Kind::Source,
                "driver.c driver.CPP driver.c++ driver.hpp driver.inl driver.tpp module.ixx \
                 module.cppm platform.m platform.mm kernel.cu start.S start.asm config.h.in \
                 module.modulemap",
            ),
            (
                Kind::Build,
                "CMakeLists.txt package.cmake OpenRGB.pro shared.pri resources.qrc dialog.ui \
                 Main.qml Makefile GNUmakefile rules.mk Makefile.am Makefile.in configure \
                 configure.ac meson.build SConstruct build.ninja OpenRGB.sln OpenRGB.vcxproj \
                 OpenRGB.vcxproj.filters project.pbxproj hidapi.pc.in vcpkg.json .clang-format",
            ),
            (
                Kind::Binary,
                "hidapi.dll HIDAPI.LIB libusb.a libusb.so libusb-1.0.so.0.3.0 libusb.dylib \
                 driver.o tool.exe WinRing0x64.sys all.pch",
            ),
        ] {
            for name in names.split_whitespace() {
                let actual = classify_name(Path::new(name)).map(|(kind, _)| kind);
                assert_eq!(actual, Some(kind), "{name}");
            }
        }
    }

    #[test]
    fn names_leave_rust_project_files_alone() {
        for name in "lib.rs build.rs Cargo.toml Cargo.lock README.md LICENSE .gitignore .gitkeep \
             endless.wat effect.wasm request.bin profile.json Info.plist 70-haste2.rules \
             launcher.cmd launcher.sh ci.yml notes.so.txt template.toml.in .c"
            .split_whitespace()
        {
            assert_eq!(classify_name(Path::new(name)), None, "{name}");
        }
    }

    #[test]
    fn headers_reveal_renamed_binaries() {
        let root = tempfile::tempdir().unwrap();
        let cases: [(&str, Vec<u8>); 9] = [
            ("elf", b"\x7fELF\x02\x01".to_vec()),
            ("archive.dat", b"!<arch>\n".to_vec()),
            ("bitcode.bin", b"BC\xc0\xde".to_vec()),
            ("mach.bin", b"\xcf\xfa\xed\xfe\x0c\0\0\x01".to_vec()),
            ("object.obj", b"\x64\x86\x02\0".to_vec()),
            ("pdb.dat", b"Microsoft C/C++ MSF 7.00\r\n".to_vec()),
            ("pe.txt", pe(0x80)),
            ("pe-far.bin", pe(0x3000)),
            ("universal", b"\xca\xfe\xba\xbe\0\0\0\x02".to_vec()),
        ];
        for (name, bytes) in &cases {
            write(root.path(), name, bytes);
        }
        let mut expected: Vec<_> = cases
            .iter()
            .map(|(name, _)| (Kind::Binary, (*name).to_owned()))
            .collect();
        expected.sort();
        assert_eq!(found(root.path()), expected);
    }

    #[test]
    fn ambiguous_files_are_judged_by_content() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "QString", "// Qt\n#include \"qstring.h\"\n");
        write(root.path(), "table.inc", "# include <stdint.h>\r\n");
        write(root.path(), "app_de.ts", "<?xml?>\n<!DOCTYPE TS>\n<TS/>");
        assert_eq!(
            found(root.path()),
            [
                (Kind::Source, "QString".to_owned()),
                (Kind::Source, "table.inc".to_owned()),
                (Kind::Build, "app_de.ts".to_owned()),
            ]
        );
    }

    #[test]
    fn legitimate_data_passes() {
        let root = tempfile::tempdir().unwrap();
        for (name, bytes) in [
            ("empty.bin", b"".as_slice()),
            ("request.bin", b"ORGB\0\0\0\0\x01\0\0\0"),
            ("short.bin", b"MZ"),
            ("mz.bin", &b"MZ".repeat(64)),
            ("coff-like.bin", b"\x64\x86\x02\0"),
            ("Example.class", b"\xca\xfe\xba\xbe\0\0\0\x41"),
            ("effect.wasm", b"\0asm\x01\0\0\0"),
            ("effect.wat", b"(module)"),
            ("cube.obj", b"v 0.0 1.0 0.0\n"),
            ("types.ts", b"export type Color = string;\n"),
            ("table.inc", b"1, 2, 3\n"),
            ("script", b"#!/bin/sh\n# include every device\n"),
            ("src/guide.md", b"```c\n#include <stdio.h>\n```\n"),
        ] {
            write(root.path(), name, bytes);
        }
        assert_eq!(found(root.path()), []);
    }

    #[test]
    fn cargo_output_is_skipped_but_other_target_directories_are_not() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "Cargo.toml", "");
        write(root.path(), "target/debug/app.exe", "");
        write(root.path(), "custom-output/CACHEDIR.TAG", CARGO_TAG);
        write(root.path(), "custom-output/debug/app.exe", "");
        write(root.path(), "src/target/shim.c", "");
        write(root.path(), "cache/CACHEDIR.TAG", "Signature: 8a47\n");
        write(root.path(), "cache/shim.c", "");

        let audit = audit(root.path()).unwrap();
        assert!(!audit.checked_index);
        assert_eq!(audit.skipped.len(), 2);
        assert_eq!(
            found(root.path()),
            [
                (Kind::Source, "cache/shim.c".to_owned()),
                (Kind::Source, "src/target/shim.c".to_owned()),
            ]
        );
    }

    #[test]
    fn tracked_files_inside_cargo_output_are_inspected() {
        let root = tempfile::tempdir().unwrap();
        git(root.path(), &["init", "--quiet"]);
        write(root.path(), "crate/Cargo.toml", "");
        write(root.path(), "crate/target/tracked.c", "");
        write(root.path(), "crate/target/blob", b"\x7fELF");
        write(root.path(), "crate/target/deleted.c", "");
        git(root.path(), &["add", "--force", "."]);
        write(root.path(), "crate/target/untracked.c", "");
        fs::remove_file(root.path().join("crate/target/deleted.c")).unwrap();

        assert!(audit(root.path()).unwrap().checked_index);
        assert_eq!(
            found(root.path()),
            [
                (Kind::Source, "crate/target/tracked.c".to_owned()),
                (Kind::Binary, "crate/target/blob".to_owned()),
            ]
        );
    }

    #[test]
    fn only_the_strict_gate_fails() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "src/lib.rs", "");
        run(root.path(), true).unwrap();
        write(root.path(), "vendor/hidapi.dll", "");
        run(root.path(), false).unwrap();
        let error = run(root.path(), true).unwrap_err().to_string();
        assert!(error.contains("vendor/hidapi.dll"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_judged_by_name_without_being_followed() {
        use std::os::unix::fs::symlink;
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), "native.c", "");
        let root = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.path().join("directory")).unwrap();
        symlink("/missing/libusb.so.1", root.path().join("library")).unwrap();
        assert_eq!(found(root.path()), [(Kind::Binary, "library".to_owned())]);
    }
}
