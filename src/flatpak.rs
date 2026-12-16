//! `cargo lacet build flatpak`: the release build as a Flatpak bundle in `target/flatpak/`, on the
//! Freedesktop runtime. The binary built here is laid out and exported with `flatpak` itself: no SDK
//! nor flatpak-builder. `appstreamcli compose` (appstream-compose) adds what software centers show.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::appimage::compile;
use crate::changelog::today;
use crate::config::{Project, project, required};
use crate::report;
use crate::tools::{Result, run, set_mode, works};
use crate::version::{current_version, in_release};

/// Where installing the bundle finds the Freedesktop runtime it runs on.
const RUNTIME_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
/// The one branch of every bundle: installing a newer one, beta or stable, updates the app.
const BRANCH: &str = "stable";

pub fn run_task(fast: bool, stable: bool, as_version: Option<&str>, reported: bool) -> Result<()> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err("build flatpak only runs on x86_64 Linux".into());
    }
    in_release(fast, stable, as_version, || {
        compile(fast, reported)?;
        let bundle = package(fast)?;
        if reported {
            report::save("Release build", &[&bundle], &[], None)?;
        }
        Ok(())
    })
}

/// Packs the binary already built by [`compile`] as a Flatpak bundle, and returns its path.
pub fn package(fast: bool) -> Result<PathBuf> {
    if !works("flatpak", "--version") {
        return Err("flatpak is not installed: install it first (package flatpak)".into());
    }
    let project = project()?;
    let flatpak = &project.config.flatpak;
    let id = required(&flatpak.id, "flatpak.id")?;
    let profile = if fast { "fast" } else { "release" };
    let version = current_version()?;
    let out = project.root.join(if fast { "target/flatpak-fast" } else { "target/flatpak" });
    let (build, repo) = (out.join("build"), out.join("repo"));
    let _ = std::fs::remove_dir_all(&build);
    let _ = std::fs::remove_dir_all(&repo);
    stage(project, &build, profile, &version)?;
    compose(&build, id)?;

    let command = format!("--command={}", project.bin());
    run(Command::new("flatpak").arg("build-finish").arg(&build).arg(command).args(&flatpak.permissions))?;
    run(Command::new("flatpak").args(["build-export", "--arch=x86_64"]).arg(&repo).arg(&build).arg(BRANCH))?;
    let bundle = out.join(format!("{}-{version}-x86_64.flatpak", project.name()));
    let _ = std::fs::remove_file(&bundle);
    run(Command::new("flatpak")
        .args(["build-bundle", "--arch=x86_64", &format!("--runtime-repo={RUNTIME_REPO}")])
        .arg(&repo)
        .arg(&bundle)
        .args([id, BRANCH]))?;
    println!("\nFlatpak: {}", bundle.display());
    Ok(bundle)
}

/// The build folder `flatpak build-finish` expects: `metadata`, and under `files/` (the app's `/app`)
/// the binary, the desktop entry and icons named after the app id, and the AppStream metadata.
fn stage(project: &Project, build: &Path, profile: &str, version: &str) -> Result<()> {
    let (root, bin, linux, flatpak) = (&project.root, project.bin(), &project.config.linux, &project.config.flatpak);
    let id = required(&flatpak.id, "flatpak.id")?;
    let runtime = required(&flatpak.runtime, "flatpak.runtime")?;
    let files = build.join("files");
    let write = |to: &str, text: &str, mode: u32| -> Result<()> {
        let to = files.join(to);
        std::fs::create_dir_all(to.parent().expect("a file path")).map_err(|e| e.to_string())?;
        std::fs::write(&to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        set_mode(&to, mode)
    };
    let put = |from: &str, to: &str, mode: u32| -> Result<()> {
        let to = files.join(to);
        std::fs::create_dir_all(to.parent().expect("a file path")).map_err(|e| e.to_string())?;
        std::fs::copy(root.join(from), &to).map_err(|e| format!("{from}: {e}"))?;
        set_mode(&to, mode)
    };
    let read = |from: &str| std::fs::read_to_string(root.join(from)).map_err(|e| format!("{from}: {e}"));

    put(&format!("target/{profile}/{bin}"), &format!("bin/{bin}"), 0o755)?;
    let desktop = read(required(&linux.desktop, "linux.desktop")?)?
        .replace(&format!("Icon={bin}"), &format!("Icon={id}"))
        .replace(&format!("StartupWMClass={bin}"), &format!("StartupWMClass={id}"));
    write(&format!("share/applications/{id}.desktop"), &desktop, 0o644)?;
    put(required(&linux.icon, "linux.icon")?, &format!("share/icons/hicolor/256x256/apps/{id}.png"), 0o644)?;
    if let Some(svg) = &linux.icon_svg {
        put(svg, &format!("share/icons/hicolor/scalable/apps/{id}.svg"), 0o644)?;
    }
    // a beta is a development release, which software centers don't offer as the latest stable one
    let kind = if version.contains('-') { " type=\"development\"" } else { "" };
    let release = format!("<releases>\n    <release version=\"{version}\" date=\"{}\"{kind}/>\n  </releases>", today());
    let metainfo = read(required(&flatpak.metainfo, "flatpak.metainfo")?)?.replace("<releases/>", &release);
    write(&format!("share/metainfo/{id}.metainfo.xml"), &metainfo, 0o644)?;

    let (platform, sdk) = (format!("org.freedesktop.Platform/x86_64/{runtime}"), format!("org.freedesktop.Sdk/x86_64/{runtime}"));
    let metadata = format!("[Application]\nname={id}\nruntime={platform}\nsdk={sdk}\ncommand={bin}\n");
    std::fs::write(build.join("metadata"), metadata).map_err(|e| e.to_string())
}

/// Composes the AppStream catalog software centers read from the bundle, as flatpak-builder does;
/// without `appstreamcli compose` the bundle still installs, with less shown (an error in CI).
fn compose(build: &Path, id: &str) -> Result<()> {
    let files = build.join("files");
    let composed = Command::new("appstreamcli")
        .args(["compose", "--prefix=/"])
        .arg(format!("--origin={id}"))
        .arg(format!("--result-root={}", files.display()))
        .arg(format!("--data-dir={}", files.join("share/app-info/xmls").display()))
        .arg(format!("--icons-dir={}", files.join("share/app-info/icons/flatpak").display()))
        .arg(format!("--components={id}"))
        .arg(&files)
        .status();
    let problem = match composed {
        Ok(status) if status.success() => return Ok(()),
        Ok(status) => format!("appstreamcli compose failed ({status})"),
        Err(e) => format!("appstreamcli compose is missing ({e}; package appstream-compose)"),
    };
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Err(format!("{problem}: the bundle would carry no AppStream catalog"));
    }
    println!("{problem}: this bundle carries no AppStream catalog");
    Ok(())
}
