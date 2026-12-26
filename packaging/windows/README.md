# Portable development packages

Creates a zip for local testing. It is not a release or an installer, and it
does not replace the publication gates in
[the project context](../../docs/PROJECT_CONTEXT.md).

Run this from the workspace root on Windows x64, Linux x64 or macOS (Intel or Apple silicon). It needs `git`
and the pinned Rust toolchain, and does not use PowerShell.

```text
cargo xtask portable
```

This builds the release executable with the lockfile unchanged, then packages
it. Cargo downloads missing dependencies during the build. To package an
executable you already built, pass its path:

```text
cargo xtask portable --exe target/release/openrustygb.exe
```

Relative and absolute paths both work. The file must be named
`openrustygb.exe` for Windows or `openrustygb` for Linux and macOS. The command reads the
platform from the file's headers and never starts the program.

Each run creates `target/portable/<name>/` with the zip, its `.sha256` file and
the unpacked files. It never overwrites or deletes earlier packages. A directory
ending in `.partial` failed and should not be used.

The command stops if the lockfile, a root, crate or vendored manifest, or a
compiled source is newer than the executable. Cargo's `openrustygb.d` supplies
the source list. After its own build, it checks for edits made since that build
started. `--allow-stale-exe` overrides the check and records the number of newer
files in the manifest. The dependency list comes from `cargo tree`, offline.

## Verification

Packaging already checks the zip. To check one again, keep its `.sha256` file
next to it and run:

```text
cargo xtask verify-portable path/to/package.zip
```

This reads the zip in memory with fixed size limits and writes nothing to disk.
It checks:

- the zip and per-file checksums, and that no unexpected or duplicate entry
  exists
- the version, platform, time and executable hash in the package name
- the recorded commit, lockfile hash and dependency list format
- the imported libraries against the executable's headers
- the license, warning and launcher

It returns a nonzero exit code if any check fails. A changed launcher template
makes packages with the old launcher fail.

## Linux

The Linux zip needs an x64 executable that uses the standard glibc loader. Its
launcher and warning come from `xtask/templates/linux`. The executable and
launcher keep their execute permission in the zip. The package does not include
udev rules or shared libraries, and may not start on a distribution older than
the one it was built on. The manifest lists shared libraries under
`importedDlls` on both platforms.

## macOS

Each ZIP contains a single-architecture `OpenRustyGB.app`. The packager reads
the minimum OS version, architecture, and linked libraries from the Mach-O
executable. It rejects universal binaries and non-system library paths.
On Apple silicon, it checks for a code signature load command. This does
not authenticate the signature or verify notarization.

Launch the app from Finder or use the executable inside
`OpenRustyGB.app/Contents/MacOS/` with explicit CLI arguments. See
[platform setup](../../docs/platforms.md) for smoke tests and device access.

## Limits

Packaging requires a Git checkout to record a source revision. Building and running the app from a source archive requires only Cargo and the usual platform build tools.


- The dependency list describes the working tree when packaged. It cannot prove
  what went into the executable.
- Native linkage has not been audited, and third-party license texts are not
  included. Do not redistribute the zip.
- Executables can contain paths from the build machine, including a user name.
