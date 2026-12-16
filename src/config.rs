//! `lacet.toml`, at the root of the repository being released: the package, the names and files of its
//! packages, and the GitHub settings. Found from the current folder upwards; the package's manifest and
//! the workspace's members come from `cargo metadata`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::tools::{Result, cargo};

/// The configuration's file name, at the repository root.
pub const FILE: &str = "lacet.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Config {
    /// The Cargo package released: its version is the release's, its binary the one packaged.
    pub package: String,
    /// The binary packaged, when it isn't named after the package.
    pub bin: Option<String>,
    /// The start of the packages' file names (`<name>-<version>-x64.msi`), the package's name by default.
    pub name: Option<String>,
    #[serde(default)]
    pub github: GitHub,
    #[serde(default)]
    pub linux: Linux,
    #[serde(default)]
    pub flatpak: Flatpak,
    #[serde(default)]
    pub windows: Windows,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct GitHub {
    /// The release workflow, in `.github/workflows/`: what `try` starts, and `status` lists the runs of.
    pub workflow: String,
    /// The checks a pull request into main must pass, as `setup` requires them.
    pub checks: Vec<String>,
    /// The repository secret the dependencies workflow pushes with, which `setup` checks for.
    pub token: Option<String>,
}

impl Default for GitHub {
    fn default() -> Self {
        Self { workflow: "release.yml".into(), checks: Vec::new(), token: None }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Linux {
    /// The desktop entry, its `Icon` and `StartupWMClass` being the binary's name.
    pub desktop: Option<String>,
    /// The icon as a 256×256 PNG, and as an SVG.
    pub icon: Option<String>,
    pub icon_svg: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Flatpak {
    /// The app id (`io.github.owner.App`), which the desktop entry, icons and metadata are named after.
    pub id: Option<String>,
    /// The version of the Freedesktop runtime (`26.08`).
    pub runtime: Option<String>,
    /// The AppStream metadata, whose `<releases/>` is filled in with the version built.
    pub metainfo: Option<String>,
    /// What the sandbox lets through, as `flatpak build-finish` options (`--share=network`).
    pub permissions: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Windows {
    /// The WiX source of the MSI.
    pub wxs: Option<String>,
    /// An empty file put beside the executable in the portable zip, for the app to notice.
    pub portable_file: Option<String>,
}

/// The value of an optional setting a task needs, or an error naming it.
pub fn required<'a>(value: &'a Option<String>, name: &str) -> Result<&'a str> {
    value.as_deref().ok_or_else(|| format!("{FILE} has no `{name}`, which this needs"))
}

/// The repository being released, and its configuration.
pub struct Project {
    pub root: PathBuf,
    pub config: Config,
    metadata: OnceLock<Result<Metadata>>,
}

/// What `cargo metadata` tells of the workspace, its paths relative to the root with `/`.
struct Metadata {
    /// The released package's manifest.
    manifest: String,
    /// Each member's name and source folder (`crates/core/src/`).
    members: Vec<(String, String)>,
}

impl Project {
    /// The binary packaged.
    pub fn bin(&self) -> &str {
        self.config.bin.as_deref().unwrap_or(&self.config.package)
    }

    /// The start of the packages' file names.
    pub fn name(&self) -> &str {
        self.config.name.as_deref().unwrap_or(&self.config.package)
    }

    /// The released package's `Cargo.toml`, from the root: the one holding its version.
    pub fn manifest(&self) -> Result<&str> {
        Ok(&self.metadata()?.manifest)
    }

    /// The workspace's members, each with its source folder from the root.
    pub fn members(&self) -> Result<&[(String, String)]> {
        Ok(&self.metadata()?.members)
    }

    fn metadata(&self) -> Result<&Metadata> {
        self.metadata.get_or_init(|| self.read_metadata()).as_ref().map_err(Clone::clone)
    }

    fn read_metadata(&self) -> Result<Metadata> {
        let output = cargo()
            .current_dir(&self.root)
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .output()
            .map_err(|e| format!("could not run cargo metadata: {e}"))?;
        if !output.status.success() {
            return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
        let base = std::fs::canonicalize(&self.root).map_err(|e| format!("{}: {e}", self.root.display()))?;
        let relative = |path: &Path| -> Option<String> {
            let path = std::fs::canonicalize(path).ok()?;
            Some(path.strip_prefix(&base).ok()?.to_string_lossy().replace('\\', "/"))
        };
        let (mut manifest, mut members) = (None, Vec::new());
        for package in metadata["packages"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let (Some(name), Some(path)) = (package["name"].as_str(), package["manifest_path"].as_str()) else { continue };
            let Some(path) = relative(Path::new(path)) else { continue };
            let folder = path.strip_suffix("Cargo.toml").unwrap_or_default();
            members.push((name.to_string(), format!("{folder}src/")));
            if name == self.config.package {
                manifest = Some(path);
            }
        }
        let package = &self.config.package;
        let manifest = manifest.ok_or_else(|| format!("{FILE} names the package `{package}`, which isn't in this workspace"))?;
        Ok(Metadata { manifest, members })
    }
}

/// The repository being released: the first folder from the current one upwards holding [`FILE`].
pub fn project() -> Result<&'static Project> {
    static PROJECT: OnceLock<Result<Project>> = OnceLock::new();
    PROJECT.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn load() -> Result<Project> {
    let current = std::env::current_dir().map_err(|e| format!("the current folder: {e}"))?;
    let root = current
        .ancestors()
        .find(|dir| dir.join(FILE).is_file())
        .ok_or_else(|| format!("no {FILE} in {} or above: run this in the repository it releases", current.display()))?;
    let text = std::fs::read_to_string(root.join(FILE)).map_err(|e| format!("{FILE}: {e}"))?;
    let config: Config = toml::from_str(&text).map_err(|e| format!("{FILE}: {e}"))?;
    Ok(Project { root: root.to_path_buf(), config, metadata: OnceLock::new() })
}
