//! Check the resolved graph, including build dependencies. A lockfile also
//! includes targets we don't build, and doesn't say which features are active.

use serde::Deserialize;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::process::{Command, Stdio};

const REVIEWED: &str = include_str!("reviewed-build-scripts.txt");
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

#[derive(Deserialize)]
struct Graph {
    packages: Vec<Package>,
    resolve: Resolution,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    source: Option<String>,
    links: Option<String>,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
}

#[derive(Deserialize)]
struct Resolution {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    features: Vec<String>,
    dependencies: Vec<String>,
}

pub fn run(root: &Path) -> Result<(), Box<dyn Error>> {
    for platform in [
        "x86_64-pc-windows-msvc",
        "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
    ] {
        audit(root, platform)?;
    }
    audit(
        &root.join("crates/openrustygb-plugins/sample-effect"),
        "wasm32-unknown-unknown",
    )
}

fn audit(root: &Path, platform: &str) -> Result<(), Box<dyn Error>> {
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "metadata",
            "--format-version=1",
            "--locked",
            "--filter-platform",
            platform,
        ])
        .stderr(Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed for {platform}").into());
    }
    let graph: Graph = serde_json::from_slice(&output.stdout)?;
    let checked = check(&graph).map_err(|why| format!("{platform}: {why}"))?;
    println!(
        "{platform}: {} packages, {checked} reviewed build scripts or link declarations",
        graph.resolve.nodes.len()
    );
    Ok(())
}

fn check(graph: &Graph) -> Result<usize, String> {
    let packages: HashMap<_, _> = graph.packages.iter().map(|p| (&p.id, p)).collect();
    let lookup = |id: &String| {
        packages
            .get(id)
            .copied()
            .ok_or_else(|| format!("unknown package {id}"))
    };
    let mut checked = 0;
    for node in &graph.resolve.nodes {
        let package = lookup(&node.id)?;
        let label = format!("{} {}", package.name, package.version);
        if package.links.is_some()
            || package
                .targets
                .iter()
                .any(|t| t.kind.iter().any(|k| k == "custom-build"))
        {
            if package.source.as_deref() != Some(REGISTRY) || !REVIEWED.lines().any(|s| s == label)
            {
                return Err(format!(
                    "{label} has an unreviewed build script or native link declaration"
                ));
            }
            checked += 1;
        }
        // This Rust helper is an unconditional dependency of wayland-backend.
        // Its build script compiles the two C logging shims only with `log`.
        let inactive_shims =
            label == "wayland-backend 0.3.17" && !node.features.iter().any(|f| f == "log");
        for id in &node.dependencies {
            let dependency = &lookup(id)?.name;
            if (dependency == "cc" && !inactive_shims)
                || matches!(dependency.as_str(), "cmake" | "cxx-build" | "autotools")
            {
                return Err(format!("{label} enables {dependency}, a native build tool"));
            }
        }
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, features: &[&str]) -> Graph {
        serde_json::from_value(serde_json::json!({
            "packages": [
                {"id":"a","name":name,"version":"0.3.17","source":REGISTRY,"targets":[{"kind":["custom-build"]}]},
                {"id":"b","name":"cc","version":"1.4.4","targets":[{"kind":["lib"]}]}
            ],
            "resolve":{"nodes":[{"id":"a","dependencies":["b"],"features":features}]}
        })).unwrap()
    }

    #[test]
    fn allows_wayland_without_its_native_logging_shims() {
        assert_eq!(
            check(&fixture("wayland-backend", &["client_system", "dlopen"])),
            Ok(1)
        );
        assert!(
            check(&fixture("wayland-backend", &["log"]))
                .unwrap_err()
                .contains("enables cc")
        );
    }

    #[test]
    fn new_build_scripts_and_local_replacements_require_review() {
        assert!(
            check(&fixture("another-crate", &[]))
                .unwrap_err()
                .contains("unreviewed")
        );
        let mut replacement = fixture("wayland-backend", &[]);
        replacement.packages[0].source = None;
        assert!(check(&replacement).is_err());
    }
}
