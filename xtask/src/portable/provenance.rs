//! Finds the executable's sources, revision and Rust dependencies.

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use super::manifest::Package;

fn cargo(root: &Path) -> Command {
    let program = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(program);
    command.current_dir(root);
    command
}

/// Returns standard output. Diagnostics go straight to the terminal.
fn capture(command: &mut Command) -> Result<String, Box<dyn Error>> {
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("cannot run {command:?}: {error}"))?;
    if !output.status.success() {
        return Err(format!("{command:?} failed: {}", output.status).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Builds the release executable and returns the path Cargo reports, which
/// respects any configured target or target directory.
pub fn build(root: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let messages = capture(cargo(root).args([
        "build",
        "--release",
        "--locked",
        "--package",
        "openrustygb",
        "--bin",
        "openrustygb",
        "--message-format=json-render-diagnostics",
    ]))?;
    check_build_links(&messages)?;
    built_executable(&messages).ok_or_else(|| "cargo build did not report openrustygb".into())
}

// A static archive can disappear into the executable and never appear in its
// import table. Check the library directives emitted by Cargo build scripts too.
pub(super) fn check_build_links(messages: &str) -> Result<(), Box<dyn Error>> {
    for line in messages.lines() {
        let message: serde_json::Value = serde_json::from_str(line)?;
        if message["reason"] != "build-script-executed" {
            continue;
        }
        let libraries = message["linked_libs"]
            .as_array()
            .ok_or("missing build script library list")?;
        for library in libraries {
            if !matches!(
                library.as_str(),
                Some("dl" | "dylib=objc" | "framework=IOKit")
            ) {
                return Err(format!(
                    "unreviewed build script link from {}: {library}",
                    message["package_id"]
                )
                .into());
            }
        }
    }
    Ok(())
}

pub fn built_executable(messages: &str) -> Option<PathBuf> {
    messages.lines().rev().find_map(|line| {
        let message: serde_json::Value = serde_json::from_str(line).ok()?;
        if message["reason"] != "compiler-artifact" || message["target"]["name"] != "openrustygb" {
            return None;
        }
        message["executable"].as_str().map(PathBuf::from)
    })
}

/// Returns the commit and whether the working tree has uncommitted changes.
pub fn revision(root: &Path) -> Result<(String, bool), Box<dyn Error>> {
    let git = |arguments: &[&str]| capture(Command::new("git").current_dir(root).args(arguments));
    let commit = git(&["rev-parse", "HEAD"])?;
    let status = git(&["--no-optional-locks", "status", "--porcelain"])?;
    Ok((commit.trim().to_owned(), !status.trim().is_empty()))
}

/// Lists normal dependencies offline, without changing the lockfile.
pub fn packages(root: &Path, triple: &str) -> Result<Vec<Package>, Box<dyn Error>> {
    let tree = capture(cargo(root).args([
        "tree",
        "--offline",
        "--locked",
        "--quiet",
        "--package",
        "openrustygb",
        "--target",
        triple,
        "--edges",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}|{l}|",
    ]))?;
    parse_tree(&tree)
}

pub fn parse_tree(tree: &str) -> Result<Vec<Package>, Box<dyn Error>> {
    let mut packages = BTreeMap::new();
    for line in tree.lines().filter(|line| !line.trim().is_empty()) {
        let malformed = || format!("unexpected cargo tree line: {line}");
        // Split from the right. A workspace path may itself contain a '|'.
        let mut fields = line.rsplitn(3, '|').skip(1);
        let license = fields.next().ok_or_else(malformed)?;
        let package = fields.next().ok_or_else(malformed)?;
        let (name, rest) = package.split_once(" v").ok_or_else(malformed)?;
        let (version, source) = rest.split_once(' ').unwrap_or((rest, ""));
        packages
            .entry((name.to_owned(), version.to_owned()))
            .or_insert_with(|| Package {
                name: name.to_owned(),
                version: version.to_owned(),
                license: if license.is_empty() {
                    "NOT DECLARED".to_owned()
                } else {
                    license.to_owned()
                },
                // Paths of workspace crates are left out on purpose.
                workspace: has_local_path(source),
            });
    }
    Ok(packages.into_values().collect())
}

fn has_local_path(source: &str) -> bool {
    source.match_indices('(').any(|(index, _)| {
        matches!(
            source.as_bytes()[index + 1..],
            [b'/', ..] | [b'a'..=b'z' | b'A'..=b'Z', b':', b'/' | b'\\', ..]
        )
    })
}

/// Returns inputs modified after `built`, newest first.
///
/// Cargo's dep-info file lists the compiled sources, which leaves out test-only
/// files. Without it, every Rust source in the workspace counts. Dep-info also
/// omits manifests, so those are always checked.
pub fn newer_sources(
    root: &Path,
    exe: &Path,
    built: SystemTime,
    allow_stale: bool,
) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut sources = vec![root.join("Cargo.lock"), root.join("Cargo.toml")];
    let dep_info = exe.with_extension("d");
    let has_dep_info = dep_info.is_file();
    let mut visit = |path: &Path| {
        if path.file_name().is_some_and(|name| name == "Cargo.toml")
            || (!has_dep_info && path.extension().is_some_and(|extension| extension == "rs"))
        {
            sources.push(path.to_path_buf());
        }
    };
    for directory in ["crates", "vendor"] {
        let directory = root.join(directory);
        if directory.is_dir() {
            crate::visit_files(&directory, &mut visit)?;
        }
    }
    if has_dep_info {
        let listed = parse_dep_info(&fs::read_to_string(&dep_info)?);
        if listed.is_empty() {
            return Err(format!("no sources listed in {}", dep_info.display()).into());
        }
        for path in listed {
            let path = root.join(path);
            if path.is_file() {
                sources.push(path);
                continue;
            }
            let message = format!("a compiled source no longer exists: {}", path.display());
            if !allow_stale {
                return Err(format!("{message}. Rebuild, or pass --allow-stale-exe").into());
            }
            eprintln!("warning: {message}");
        }
    }
    sources.sort();
    sources.dedup();
    let mut newer = Vec::new();
    for path in sources {
        let modified = fs::metadata(&path)
            .and_then(|metadata| metadata.modified())
            .map_err(|error| format!("cannot check {}: {error}", path.display()))?;
        if modified > built {
            newer.push((modified, path));
        }
    }
    newer.sort_by(|a, b| b.cmp(a));
    Ok(newer.into_iter().map(|(_, path)| path).collect())
}

/// Parses `target: source source`, where a backslash escapes only a space.
pub fn parse_dep_info(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let Some((_, sources)) = line.split_once(": ") else {
            continue;
        };
        let mut current = String::new();
        let mut characters = sources.chars().peekable();
        while let Some(character) = characters.next() {
            if character == '\\' && characters.next_if_eq(&' ').is_some() {
                current.push(' ');
            } else if character == ' ' {
                paths.push(PathBuf::from(std::mem::take(&mut current)));
            } else {
                current.push(character);
            }
        }
        paths.push(PathBuf::from(current));
    }
    paths.retain(|path| !path.as_os_str().is_empty());
    paths
}
