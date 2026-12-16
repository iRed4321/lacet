//! `cargo lacet build linux`: the .deb, the AppImage and the Flatpak (when `lacet.toml` gives its id) from a single
//! release build (see `build deb`, `build appimage` and `build flatpak`), in `target/debian/`, `target/appimage/`
//! and `target/flatpak/`.

use crate::config::project;
use crate::tools::Result;
use crate::version::in_release;
use crate::{appimage, deb, flatpak, report};

pub fn run_task(fast: bool, stable: bool, as_version: Option<&str>, with_zip: bool, reported: bool) -> Result<()> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err("build linux only runs on x86_64 Linux".into());
    }
    in_release(fast, stable, as_version, || {
        appimage::compile(fast, reported)?;
        let appimage = appimage::package(fast, with_zip)?;
        let deb = deb::build(fast, with_zip, true)?;
        let flatpak = if project()?.config.flatpak.id.is_some() { Some(flatpak::package(fast)?) } else { None };
        if reported {
            let packages: Vec<&std::path::Path> =
                [Some(appimage.as_path()), Some(deb.as_path()), flatpak.as_deref()].into_iter().flatten().collect();
            report::save("Release build", &packages, &[], None)?;
        }
        Ok(())
    })
}
