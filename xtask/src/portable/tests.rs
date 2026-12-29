use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::manifest::{Package, Source};
use super::provenance::{built_executable, newer_sources, parse_dep_info, parse_tree};
use super::{
    Input, LICENSE_NAME, MANIFEST_NAME, Options, Platform, Utc, WARNING_NAME, binary, launcher,
    sha256, sidecar_path, verify, write_package,
};

type Entries = Vec<(String, Vec<u8>)>;
type Edit = fn(&mut Entries);

fn put(bytes: &mut [u8], offset: usize, value: &[u8]) {
    bytes[offset..offset + value.len()].copy_from_slice(value);
}

/// Header-only x64 PE that imports `KERNEL32.dll` and delay-loads `hid.dll`.
fn fake_pe() -> Vec<u8> {
    let mut b = vec![0; 0x400];
    put(&mut b, 0, b"MZ");
    put(&mut b, 0x3c, &0x40_u32.to_le_bytes());
    put(&mut b, 0x40, b"PE\0\0");
    put(&mut b, 0x44, &0x8664_u16.to_le_bytes());
    put(&mut b, 0x46, &1_u16.to_le_bytes());
    put(&mut b, 0x54, &240_u16.to_le_bytes());
    put(&mut b, 0x56, &0x0022_u16.to_le_bytes());
    let optional = 0x58;
    put(&mut b, optional, &0x20b_u16.to_le_bytes());
    put(&mut b, optional + 108, &16_u32.to_le_bytes());
    for (index, address, size) in [(1, 0x1000_u32, 40_u32), (13, 0x1040, 64)] {
        put(&mut b, optional + 112 + 8 * index, &address.to_le_bytes());
        put(&mut b, optional + 116 + 8 * index, &size.to_le_bytes());
    }
    let section = optional + 240;
    put(&mut b, section, b".rdata");
    for (field, value) in [(8, 0x200_u32), (12, 0x1000), (16, 0x200), (20, 0x200)] {
        put(&mut b, section + field, &value.to_le_bytes());
    }
    for (field, value) in [(0, 0x10f0_u32), (12, 0x10c0), (16, 0x10f0)] {
        put(&mut b, 0x200 + field, &value.to_le_bytes());
    }
    for (field, value) in [(0, 1_u32), (4, 0x10d0), (8, 0x10f0), (12, 0x10f0)] {
        put(&mut b, 0x240 + field, &value.to_le_bytes());
    }
    put(&mut b, 0x2c0, b"KERNEL32.dll\0");
    put(&mut b, 0x2d0, b"hid.dll\0");
    b
}

/// Header-only x64 ELF that uses the glibc loader and needs `libc.so.6`.
fn fake_elf() -> Vec<u8> {
    let mut b = vec![0; 0x300];
    put(&mut b, 0, b"\x7fELF\x02\x01\x01");
    for (offset, value) in [
        (16, 3_u16), // ET_DYN
        (18, 62),    // EM_X86_64
        (52, 64),
        (54, 56),
        (56, 1),
        (58, 64),
        (60, 3),
        (62, 2),
    ] {
        put(&mut b, offset, &value.to_le_bytes());
    }
    put(&mut b, 20, &1_u32.to_le_bytes());
    put(&mut b, 32, &0x40_u64.to_le_bytes());
    put(&mut b, 40, &0x100_u64.to_le_bytes());
    let loader = b"/lib64/ld-linux-x86-64.so.2\0";
    put(&mut b, 0x40, &3_u32.to_le_bytes()); // PT_INTERP
    put(&mut b, 0x48, &0x80_u64.to_le_bytes());
    put(&mut b, 0x60, &28_u64.to_le_bytes());
    put(&mut b, 0x80, loader);
    // Section 1 is SHT_DYNAMIC, linked to section 2, an SHT_STRTAB.
    for (index, kind, link, offset, size, entry) in [
        (1, 6_u32, 2_u32, 0x200_u64, 32_u64, 16_u64),
        (2, 3, 0, 0x240, 11, 0),
    ] {
        let header = 0x100 + 64 * index;
        put(&mut b, header + 4, &kind.to_le_bytes());
        put(&mut b, header + 24, &offset.to_le_bytes());
        put(&mut b, header + 32, &size.to_le_bytes());
        put(&mut b, header + 40, &link.to_le_bytes());
        put(&mut b, header + 56, &entry.to_le_bytes());
    }
    put(&mut b, 0x200, &1_u64.to_le_bytes()); // DT_NEEDED
    put(&mut b, 0x208, &1_u64.to_le_bytes());
    put(&mut b, 0x240, b"\0libc.so.6\0");
    b
}

const ARM64: (u32, u32) = (0x0100_000c, 0);
const INTEL: (u32, u32) = (0x0100_0007, 3);
const APPKIT: &str = "/System/Library/Frameworks/AppKit.framework/AppKit";

/// Header-only Mach-O with a loader, an entry point and the given commands.
fn fake_macho((cpu, subtype): (u32, u32), commands: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![
        text_command(0xe, &[12], "/usr/lib/dyld"),
        command(0x8000_0028, &[0; 4]),
    ];
    all.extend_from_slice(commands);
    let size = all.iter().map(Vec::len).sum::<usize>();
    let fields = [
        0xfeed_facf,
        cpu,
        subtype,
        2, // MH_EXECUTE
        u32::try_from(all.len()).unwrap(),
        u32::try_from(size).unwrap(),
        0,
        0,
    ];
    let mut bytes = fields.map(u32::to_le_bytes).concat();
    bytes.extend(all.concat());
    bytes
}

fn command(kind: u32, fields: &[u32]) -> Vec<u8> {
    text_command(kind, fields, "")
}

/// A load command with fixed fields, then text padded to eight bytes.
fn text_command(kind: u32, fields: &[u32], text: &str) -> Vec<u8> {
    let mut body = fields
        .iter()
        .flat_map(|field| field.to_le_bytes())
        .collect::<Vec<_>>();
    if !text.is_empty() {
        body.extend(text.bytes().chain([0]));
    }
    body.resize(body.len().next_multiple_of(8), 0);
    let size = u32::try_from(body.len() + 8).unwrap();
    [&kind.to_le_bytes()[..], &size.to_le_bytes(), &body].concat()
}

/// `LC_BUILD_VERSION` for macOS 11, unless `platform` is not 1.
fn build_version(platform: u32) -> Vec<u8> {
    command(0x32, &[platform, 0x000b_0000, 0x000f_0000, 0])
}

fn dylib(kind: u32, path: &str) -> Vec<u8> {
    text_command(kind, &[24, 0, 0, 0], path)
}

fn mac_arm() -> Vec<u8> {
    fake_macho(
        ARM64,
        &[
            build_version(1),
            dylib(0xc, "/usr/lib/libSystem.B.dylib"),
            dylib(0x8000_0018, APPKIT),
            command(0x1d, &[0, 0]),
        ],
    )
}

/// Uses `LC_VERSION_MIN_MACOSX` and has no signature, unlike `mac_arm`.
fn mac_intel() -> Vec<u8> {
    fake_macho(
        INTEL,
        &[
            command(0x24, &[0x000a_0c00, 0x000f_0000]),
            dylib(0xc, "/usr/lib/libSystem.B.dylib"),
        ],
    )
}

fn input(exe: Vec<u8>) -> Input {
    let package = |name: &str, version: &str, workspace| Package {
        name: name.to_owned(),
        version: version.to_owned(),
        license: "GPL-2.0-only".to_owned(),
        workspace,
    };
    Input {
        binary: binary::inspect(&exe).expect("inspect executable"),
        exe,
        exe_modified: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        built_from: "target/release/openrustygb".to_owned(),
        newer_source_files: 0,
        source: Source {
            commit: "4".repeat(40),
            uncommitted_changes: true,
            cargo_lock_sha256: "a".repeat(64),
        },
        packages: vec![
            package("openrustygb", "0.0.1", true),
            package("serde", "1.0.0", false),
        ],
        created: UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
    }
}

fn packaged(exe: Vec<u8>) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (zip, _) = write_package(&input(exe), directory.path()).expect("write package");
    (directory, zip)
}

/// Zips the original unpacked files after an edit, with a matching checksum.
fn rewrite(zip: &Path, edit: impl FnOnce(&mut Entries)) {
    rewrite_with_mode(zip, 0o755, edit);
}

fn rewrite_with_mode(zip: &Path, mode: u32, edit: impl FnOnce(&mut Entries)) {
    let root = zip.file_stem().unwrap().to_str().unwrap();
    let unpacked = zip.with_extension("");
    let platform = package_platform(root);
    let mut entries = platform
        .files()
        .into_iter()
        .map(|path| {
            let bytes = fs::read(unpacked.join(path)).unwrap();
            (format!("{root}/{path}"), bytes)
        })
        .collect();
    edit(&mut entries);
    let mut writer = ZipWriter::new(fs::File::create(zip).unwrap());
    for (name, bytes) in entries {
        let options = SimpleFileOptions::default()
            .system(zip::System::Unix)
            .unix_permissions(mode);
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    seal(zip);
}

fn package_platform(package: &str) -> Platform {
    Platform::ALL
        .into_iter()
        .find(|platform| package.contains(platform.key()))
        .unwrap()
}

fn seal(zip: &Path) {
    let hash = sha256(&fs::read(zip).unwrap());
    let name = zip.file_name().unwrap().to_str().unwrap();
    fs::write(sidecar_path(zip), format!("{hash}  {name}\n")).unwrap();
}

fn position(entries: &Entries, name: &str) -> usize {
    let suffix = format!("/{name}");
    entries
        .iter()
        .position(|(path, _)| path.ends_with(&suffix))
        .unwrap()
}

fn edit_manifest(entries: &mut Entries, edit: impl FnOnce(&mut serde_json::Value)) {
    let at = position(entries, MANIFEST_NAME);
    let mut manifest = serde_json::from_slice(&entries[at].1).unwrap();
    edit(&mut manifest);
    entries[at].1 = serde_json::to_vec(&manifest).unwrap();
}

/// Replaces one file and keeps the manifest's checksum for it correct.
fn replace_listed(entries: &mut Entries, name: &str, bytes: &[u8]) {
    let at = position(entries, name);
    entries[at].1 = bytes.to_vec();
    edit_manifest(entries, |manifest| {
        let files = manifest["files"].as_array_mut().unwrap();
        let file = files.iter_mut().find(|file| file["path"] == name).unwrap();
        file["bytes"] = bytes.len().into();
        file["sha256"] = sha256(bytes).into();
    });
}

fn assert_rejected(zip: &Path, expected: &str) {
    let error = verify::verify(zip).expect_err(expected).to_string();
    assert!(error.contains(expected), "expected {expected:?}: {error}");
}

#[test]
fn windows_package_round_trips_with_the_script_layout() {
    let (directory, zip) = packaged(fake_pe());
    let name = format!(
        "openrustygb-0.0.1-dev-windows-x64-20231114T221320123Z-{}",
        &sha256(&fake_pe())[..8]
    );
    assert_eq!(
        zip,
        directory.path().join(&name).join(format!("{name}.zip"))
    );
    assert!(!directory.path().join(format!("{name}.partial")).exists());
    let unpacked = zip.with_extension("");
    for file in Platform::Windows.files() {
        assert!(unpacked.join(file).is_file(), "missing {file}");
    }
    let launcher = fs::read_to_string(unpacked.join("OpenRustyGB-GUI.cmd")).unwrap();
    assert_eq!(
        launcher.matches('\n').count(),
        launcher.matches("\r\n").count()
    );

    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(unpacked.join(MANIFEST_NAME)).unwrap()).unwrap();
    assert_eq!(manifest["createdUtc"], "2023-11-14T22:13:20Z");
    assert_eq!(manifest["target"], "x86_64-pc-windows-msvc");
    assert_eq!(manifest["source"]["uncommittedChanges"], true);
    assert_eq!(manifest["executable"]["importedDlls"][0], "KERNEL32.dll");
    assert_eq!(manifest["executable"]["delayLoadedDlls"][0], "hid.dll");
    assert_eq!(verify::verify(&zip).unwrap().files, 5);
}

#[test]
fn linux_package_round_trips_with_executable_modes() {
    let (_directory, zip) = packaged(fake_elf());
    let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
    let root = zip.file_stem().unwrap().to_str().unwrap();
    for (file, mode) in [
        ("openrustygb", 0o755),
        ("openrustygb-gui.sh", 0o755),
        (WARNING_NAME, 0o644),
    ] {
        let entry = archive.by_name(&format!("{root}/{file}")).unwrap();
        assert_eq!(entry.unix_mode().unwrap() & 0o777, mode, "{file}");
    }
    let launcher = fs::read(zip.with_extension("").join("openrustygb-gui.sh")).unwrap();
    assert!(launcher.starts_with(b"#!/bin/sh\n") && !launcher.contains(&b'\r'));
    let imports = binary::inspect(&fake_elf()).unwrap().imports;
    assert_eq!(imports, ["libc.so.6"]);
}

#[test]
fn macos_packages_round_trip_as_app_bundles() {
    for (exe, key, triple, minimum) in [
        (mac_arm(), "macos-arm64", "aarch64-apple-darwin", "11.0.0"),
        (mac_intel(), "macos-x64", "x86_64-apple-darwin", "10.12.0"),
    ] {
        let (_directory, zip) = packaged(exe.clone());
        let root = zip.file_stem().unwrap().to_str().unwrap();
        assert!(root.starts_with(&format!("openrustygb-0.0.1-dev-{key}-2023")));
        let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
        for (file, mode) in [
            ("OpenRustyGB.app/Contents/MacOS/openrustygb", 0o755),
            ("OpenRustyGB.app/Contents/Info.plist", 0o644),
            (WARNING_NAME, 0o644),
        ] {
            let entry = archive.by_name(&format!("{root}/{file}")).unwrap();
            assert_eq!(entry.unix_mode().unwrap() & 0o777, mode, "{file}");
        }

        let unpacked = zip.with_extension("");
        let contents = unpacked.join("OpenRustyGB.app").join("Contents");
        assert_eq!(
            fs::read(contents.join("MacOS").join("openrustygb")).unwrap(),
            exe
        );
        let plist = fs::read_to_string(contents.join("Info.plist")).unwrap();
        for (name, value) in [
            ("CFBundleExecutable", "openrustygb"),
            ("CFBundleShortVersionString", "0.0.1"),
            ("CFBundleVersion", "0.0.1"),
            ("LSMinimumSystemVersion", minimum),
        ] {
            let expected = format!("<key>{name}</key>\n\t<string>{value}</string>");
            assert!(plist.contains(&expected), "{name}: {plist}");
        }
        assert!(!plist.contains(['@', '\r']));

        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(unpacked.join(MANIFEST_NAME)).unwrap()).unwrap();
        assert_eq!(manifest["target"], triple);
        assert_eq!(
            manifest["executable"]["path"],
            "OpenRustyGB.app/Contents/MacOS/openrustygb"
        );
        assert_eq!(verify::verify(&zip).unwrap().files, 5);
    }
    let binary = binary::inspect(&mac_arm()).unwrap();
    assert_eq!(binary.imports, [APPKIT, "/usr/lib/libSystem.B.dylib"]);
    let plist = launcher(&binary, "1.2.3-beta.1");
    assert!(plist.contains("<string>1.2.3</string>") && !plist.contains("beta"));
}

#[test]
fn verification_rejects_altered_app_bundles() {
    let (_directory, zip) = packaged(mac_arm());
    rewrite(&zip, |entries| {
        let path = "OpenRustyGB.app/Contents/Info.plist";
        let at = position(entries, path);
        let plist = String::from_utf8(entries[at].1.clone()).unwrap();
        replace_listed(entries, path, plist.replace("11.0.0", "10.0.0").as_bytes());
    });
    assert_rejected(&zip, "launcher differs");
    rewrite_with_mode(&zip, 0o644, |_| {});
    assert_rejected(&zip, "package entry is not executable");

    // An Intel program under an Apple silicon package name.
    let (_directory, zip) = packaged(mac_intel());
    let to_arm = |text: &str| text.replace("macos-x64", "macos-arm64");
    rewrite(&zip, |entries| {
        for (path, _) in entries.iter_mut() {
            *path = to_arm(path);
        }
        edit_manifest(entries, |manifest| {
            manifest["target"] = Platform::MacArm.triple().into();
        });
    });
    let renamed = zip.with_file_name(to_arm(zip.file_name().unwrap().to_str().unwrap()));
    fs::rename(&zip, &renamed).unwrap();
    seal(&renamed);
    assert_rejected(&renamed, "for another platform");
}

#[test]
fn only_portable_thin_macos_programs_are_accepted() {
    let version = || build_version(1);
    let signature = || command(0x1d, &[0, 0]);
    let mut library = mac_arm();
    put(&mut library, 12, &6_u32.to_le_bytes());
    let mut truncated = mac_arm();
    truncated.truncate(100);
    let mut fat = vec![0; 64];
    put(&mut fat, 0, &[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2]);
    for (expected, bytes) in [
        ("universal", fat),
        ("not a macOS program", library),
        ("", truncated),
        (
            "arm64 or x64",
            fake_macho((ARM64.0, 0x8000_0002), &[version(), signature()]),
        ),
        ("arm64 or x64", fake_macho((INTEL.0, 8), &[version()])),
        ("no code signature", fake_macho(ARM64, &[version()])),
        ("minimum macOS version", fake_macho(INTEL, &[])),
        ("other than macOS", fake_macho(INTEL, &[build_version(2)])),
        (
            "/opt/homebrew/lib/libusb.dylib",
            fake_macho(
                INTEL,
                &[version(), dylib(0xc, "/opt/homebrew/lib/libusb.dylib")],
            ),
        ),
        (
            "@rpath/libx.dylib",
            fake_macho(INTEL, &[version(), dylib(0x8000_0018, "@rpath/libx.dylib")]),
        ),
        (
            "/usr/lib/../local/libx.dylib",
            fake_macho(
                INTEL,
                &[version(), dylib(0xc, "/usr/lib/../local/libx.dylib")],
            ),
        ),
    ] {
        let error = binary::inspect(&bytes).expect_err(expected).to_string();
        assert!(error.contains(expected), "expected {expected:?}: {error}");
    }
}

#[test]
fn existing_output_is_never_replaced() {
    let (directory, zip) = packaged(fake_pe());
    let before = fs::read(&zip).unwrap();
    let error = write_package(&input(fake_pe()), directory.path()).unwrap_err();
    assert!(error.to_string().contains("output already exists"));
    assert_eq!(fs::read(&zip).unwrap(), before);
}

#[test]
fn verification_rejects_a_bad_name_or_checksum() {
    let (directory, zip) = packaged(fake_pe());
    let renamed = directory.path().join("package.zip");
    fs::copy(&zip, &renamed).unwrap();
    assert_rejected(&renamed, "unexpected portable package name");

    let mut bytes = fs::read(&zip).unwrap();
    bytes[100] ^= 1;
    fs::write(&zip, bytes).unwrap();
    assert_rejected(&zip, "zip checksum mismatch");
    fs::remove_file(sidecar_path(&zip)).unwrap();
    assert_rejected(&zip, "cannot open");
}

#[test]
fn verification_rejects_unexpected_zip_entries() {
    let (_directory, zip) = packaged(fake_pe());
    rewrite(&zip, |entries| {
        entries.push(("../extra.dll".to_owned(), vec![1]));
    });
    assert_rejected(&zip, "unexpected zip entry count");

    rewrite(&zip, |entries| entries[0].0 = "../extra.dll".to_owned());
    assert_rejected(&zip, "cannot read package entry");

    // Zip writers refuse equal names, so write a decoy and patch its name.
    rewrite(&zip, |entries| {
        let at = position(entries, WARNING_NAME);
        entries[at].0 = entries[at].0.replace(WARNING_NAME, "LICENSE.tmp");
    });
    let mut bytes = fs::read(&zip).unwrap();
    for at in 0..bytes.len() - 11 {
        if bytes[at..].starts_with(b"LICENSE.tmp") {
            put(&mut bytes, at, LICENSE_NAME.as_bytes());
        }
    }
    fs::write(&zip, bytes).unwrap();
    seal(&zip);
    assert_rejected(&zip, "duplicate zip entries");
}

#[test]
fn verification_bounds_decompression() {
    let (_directory, zip) = packaged(fake_pe());
    rewrite(&zip, |entries| {
        let at = position(entries, LICENSE_NAME);
        entries[at].1 = vec![b' '; 4 * 1024 * 1024 + 1];
    });
    assert_rejected(&zip, "LICENSE.txt is larger than");
}

#[test]
fn verification_rejects_altered_contents() {
    let cases: [(&str, Edit); 11] = [
        ("manifest checksum mismatch: WARNING.txt", |entries| {
            let at = position(entries, WARNING_NAME);
            entries[at].1.push(b'!');
        }),
        ("lacks the experimental warning", |entries| {
            replace_listed(entries, WARNING_NAME, b"stable");
        }),
        ("not GPL version 2", |entries| {
            replace_listed(entries, LICENSE_NAME, b"MIT");
        }),
        ("launcher differs", |entries| {
            replace_listed(entries, "OpenRustyGB-GUI.cmd", b"@echo off");
        }),
        ("executable checksum mismatch", |entries| {
            replace_listed(entries, "openrustygb.exe", b"MZ");
        }),
        ("non-release build", |entries| {
            edit_manifest(entries, |manifest| manifest["release"] = true.into());
        }),
        ("does not match the package name", |entries| {
            edit_manifest(entries, |manifest| manifest["version"] = "9.9.9".into());
        }),
        ("lacks source provenance", |entries| {
            edit_manifest(entries, |manifest| {
                manifest["source"]["commit"] = "".into();
            });
        }),
        ("library imports differ", |entries| {
            edit_manifest(entries, |manifest| {
                manifest["executable"]["importedDlls"] = serde_json::json!([]);
            });
        }),
        ("dependency list lacks", |entries| {
            edit_manifest(entries, |manifest| {
                manifest["dependencies"]["packages"] = serde_json::json!([]);
            });
        }),
        ("invalid manifest file count", |entries| {
            edit_manifest(entries, |manifest| {
                manifest["files"].as_array_mut().unwrap().pop();
            });
        }),
    ];
    let (_directory, zip) = packaged(fake_pe());
    for (expected, edit) in cases {
        rewrite(&zip, edit);
        assert_rejected(&zip, expected);
    }
    rewrite(&zip, |_| {});
    verify::verify(&zip).expect("an unedited rewrite stays valid");
}

#[test]
fn only_x64_programs_are_accepted() {
    let mut dll = fake_pe();
    put(&mut dll, 0x56, &0x2022_u16.to_le_bytes());
    let mut arm = fake_pe();
    put(&mut arm, 0x44, &0xaa64_u16.to_le_bytes());
    let mut musl = fake_elf();
    put(&mut musl, 0x80, b"/lib/ld-musl-x86_64.so.1\0\0\0");
    let mut bad_import = fake_pe();
    put(&mut bad_import, 0x20c, &0xffff_0000_u32.to_le_bytes());
    for bytes in [dll, arm, musl, bad_import, b"#!/bin/sh\n".to_vec()] {
        assert!(binary::inspect(&bytes).is_err());
    }
}

#[test]
fn build_script_link_checks_cover_static_archives() {
    use super::provenance::check_build_links;
    check_build_links(
        r#"{"reason":"build-script-executed","linked_libs":["framework=IOKit","dylib=objc"]}"#,
    )
    .unwrap();
    assert!(
        check_build_links(r#"{"reason":"build-script-executed","linked_libs":["static=hidapi"]}"#)
            .is_err()
    );
}

#[test]
fn unknown_library_imports_block_portable_packages() {
    let mut pe = binary::inspect(&fake_pe()).unwrap();
    pe.imports.push("D3D11.DLL".into());
    pe.delay_imports
        .push("api-ms-win-core-winrt-error-l1-1-0.dll".into());
    pe.check_imports().unwrap();
    pe.imports.push("api-ms-win-core-unknown.dll".into());
    pe.delay_imports.push("hidapi.dll".into());
    let error = pe.check_imports().unwrap_err().to_string();
    assert!(error.contains("api-ms-win-core-unknown.dll"));
    assert!(error.contains("hidapi.dll"));
    let mut elf = binary::inspect(&fake_elf()).unwrap();
    elf.imports
        .extend(["libxcb.so.1", "libxkbcommon-x11.so.0", "libxkbcommon.so.0"].map(String::from));
    elf.check_imports().unwrap();
    elf.imports.push("libxcb.so.2".into());
    elf.imports.push("libstdc++.so.6".into());
    let error = elf.check_imports().unwrap_err().to_string();
    assert!(error.contains("libxcb.so.2"));
    assert!(error.contains("libstdc++.so.6"));
}

#[test]
#[cfg(any(
    target_os = "macos",
    all(
        target_arch = "x86_64",
        any(target_env = "msvc", all(target_os = "linux", target_env = "gnu"))
    )
))]
fn imports_are_read_from_a_real_program() {
    let program = fs::read(std::env::current_exe().unwrap()).unwrap();
    let imports = binary::inspect(&program).unwrap().imports;
    let expected = if cfg!(windows) {
        "KERNEL32.dll"
    } else if cfg!(target_os = "macos") {
        "/usr/lib/libSystem.B.dylib"
    } else {
        "libc.so.6"
    };
    assert!(
        imports
            .iter()
            .any(|name| name.eq_ignore_ascii_case(expected)),
        "{imports:?}"
    );
}

#[test]
fn options_require_a_path_and_reject_unknown_arguments() {
    let parse = |arguments: &[&str]| {
        let arguments = arguments
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        Options::parse(&arguments)
    };
    assert_eq!(parse(&[]), Ok(Options::default()));
    assert_eq!(
        parse(&["--allow-stale-exe", "--exe", "a b.exe"]),
        Ok(Options {
            exe: Some(PathBuf::from("a b.exe")),
            allow_stale: true
        })
    );
    assert!(parse(&["--exe"]).is_err());
    assert!(parse(&["--exe", "--allow-stale-exe"]).is_err());
    assert!(parse(&["--exe", "a", "--exe", "b"]).is_err());
    assert!(parse(&["--run"]).is_err());
}

#[test]
fn cargo_output_is_parsed_without_local_paths() {
    let tree = "openrustygb v0.0.1 (D:\\src dir\\app)|GPL-2.0-only|\n\
                serde_derive v1.0.2 (proc-macro)|MIT OR Apache-2.0|\n\
                local v0.1.0 (/home/me/local)||\n\
                forked v2.0.0 (https://example.com/x#abc)|MIT|\n\
                serde_derive v1.0.2 (proc-macro)|MIT OR Apache-2.0| (*)\n";
    let packages = parse_tree(tree).unwrap();
    let summary = packages
        .iter()
        .map(|package| {
            (
                package.name.as_str(),
                package.version.as_str(),
                package.license.as_str(),
                package.workspace,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        summary,
        [
            ("forked", "2.0.0", "MIT", false),
            ("local", "0.1.0", "NOT DECLARED", true),
            ("openrustygb", "0.0.1", "GPL-2.0-only", true),
            ("serde_derive", "1.0.2", "MIT OR Apache-2.0", false),
        ]
    );
    assert!(parse_tree("error").is_err());

    let messages = concat!(
        r#"{"reason":"compiler-artifact","target":{"name":"openrustygb"},"executable":"/t/openrustygb"}"#,
        "\n",
        r#"{"reason":"build-finished","success":true}"#
    );
    assert_eq!(
        built_executable(messages),
        Some(PathBuf::from("/t/openrustygb"))
    );
}

#[test]
fn dep_info_keeps_escaped_spaces_and_windows_separators() {
    assert_eq!(
        parse_dep_info("D:\\out\\openrustygb.exe: D:\\a\\lib.rs D:\\my\\ dir\\b.rs\n"),
        [
            PathBuf::from("D:\\a\\lib.rs"),
            PathBuf::from("D:\\my dir\\b.rs")
        ]
    );
}

#[test]
fn stale_sources_are_found_from_dep_info_and_manifests() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let member = root.join("crates").join("app");
    fs::create_dir_all(&member).unwrap();
    for path in [
        root.join("Cargo.lock"),
        root.join("Cargo.toml"),
        member.join("Cargo.toml"),
        member.join("lib.rs"),
        member.join("test.rs"),
    ] {
        fs::write(path, "").unwrap();
    }
    let exe = root.join("openrustygb.exe");
    let count = |built, stale| newer_sources(root, &exe, built, stale).map(|paths| paths.len());
    assert_eq!(count(UNIX_EPOCH, false).unwrap(), 5);

    let dep_info = "openrustygb.exe: crates/app/lib.rs\n";
    fs::write(root.join("openrustygb.d"), dep_info).unwrap();
    assert_eq!(count(UNIX_EPOCH, false).unwrap(), 4);
    let later = SystemTime::now() + Duration::from_secs(60);
    assert_eq!(count(later, false).unwrap(), 0);

    fs::remove_file(member.join("lib.rs")).unwrap();
    assert!(count(later, false).is_err());
    assert_eq!(count(later, true).unwrap(), 0);
}

#[test]
fn utc_dates_handle_leap_days() {
    for (seconds, expected) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_735_689_599, "2024-12-31T23:59:59Z"),
    ] {
        let time = UNIX_EPOCH + Duration::from_secs(seconds);
        assert_eq!(Utc::from_system(time).unwrap().iso(), expected);
    }
}
