//! `cargo lacet`: releases of a Rust app on GitHub, from a `next` branch of betas and a `main` branch of stable
//! releases and fixes, and its packages (MSI, portable zip, .deb, AppImage, Flatpak). Set up by `lacet.toml`
//! at the repository root; run as `cargo lacet <command>` once `cargo-lacet` is on the PATH.

mod appimage;
mod changelog;
mod config;
mod deb;
mod deps;
mod flatpak;
mod linux;
mod plan;
mod releases;
mod report;
mod tools;
mod version;
mod windows;

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(bin_name = "cargo lacet", version, about = "Releases and packages of a Rust app on GitHub (set up by lacet.toml)")]
struct Cli {
    /// What to do; a beta of next when left out
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Releases(releases::Releases),
    /// In the release workflow: what its run releases, as the step's outputs `sha`, `version` and `try`
    Plan {
        /// The workflow's `request` input, when started by hand: `try` or `beta`
        #[arg(long)]
        request: Option<String>,
        /// The merged pull request's branch, when a pull request started it
        #[arg(long)]
        head_ref: Option<String>,
        /// The commit released: the pull request's merge commit, else the one the run is on
        #[arg(long)]
        sha: String,
    },
    /// Print the version a release request releases, from the latest tags
    NextVersion {
        /// beta, beta-minor, beta-major, stable, stable-minor, stable-major, fix, or a stable version to check
        request: String,
        /// Print the version of this run's try build of it instead, just below it
        #[arg(long = "try", value_name = "RUN")]
        try_run: Option<u64>,
    },
    /// Print a stable version's section of CHANGELOG.md, its release notes
    ReleaseNotes {
        /// The version, as `next-version` prints it
        version: String,
    },
    /// Build the packages of a release, or of the working tree
    #[command(subcommand)]
    Build(Build),
    /// The MSI around any executable (a stand-in app, quick to build, to try the installer)
    Msi {
        /// The executable the MSI installs
        #[arg(long)]
        exe: PathBuf,
        /// The version to build it as (e.g. 1.2.0 or 1.3.0-beta.2)
        #[arg(long)]
        version: String,
        /// The MSI to write
        #[arg(long)]
        out: PathBuf,
    },
    /// Save what the last `cargo … --timings` build compiled as one step of the CI report, in target/reports
    ReportBuild {
        /// The step's name in the report (e.g. "Tests")
        step: String,
        /// A test run's results, from its nextest JUnit file: `NAME=FILE`, repeatable (a missing file is skipped)
        #[arg(long = "tests", value_name = "NAME=FILE")]
        tests: Vec<String>,
        /// The coverage, from `cargo llvm-cov report --json --summary-only` (a missing file is skipped)
        #[arg(long, value_name = "FILE")]
        coverage: Option<PathBuf>,
    },
    /// Merge the saved reports into one summary comparing the systems, also the GitHub job summary
    Report {
        /// The summary's heading
        title: String,
        /// Where the saved reports are (searched recursively), target/reports by default
        #[arg(long)]
        dir: Option<PathBuf>,
    },
}

/// Which release is built, for every package.
#[derive(Args)]
struct Release {
    /// Use the `fast` profile (no LTO, quicker link) and build the working tree, not a release; output in target/<package>-fast
    #[arg(long)]
    fast: bool,
    /// Build the latest stable release instead of the latest one
    #[arg(long)]
    stable: bool,
    /// Build the working tree as this version (in the release profile, or the `fast` one), as the release workflow does
    #[arg(long, value_name = "VERSION", conflicts_with = "stable")]
    as_version: Option<String>,
}

#[derive(Subcommand)]
enum Build {
    /// Executable, MSI installer and portable zip, in target/windows
    Windows {
        #[command(flatten)]
        release: Release,
        /// Run `cargo clean` first
        #[arg(long)]
        clean: bool,
        /// Skip the MSI installer
        #[arg(long)]
        skip_installer: bool,
        /// Also zip the MSI
        #[arg(long)]
        with_zip: bool,
        /// Build with `cargo --timings` and save it, with the packages, as the "Release build" step of the CI report
        #[arg(long = "report")]
        reported: bool,
    },
    /// The .deb, the AppImage and the Flatpak from a single build (needs cargo-deb, and flatpak for the Flatpak)
    Linux {
        #[command(flatten)]
        release: Release,
        /// Also zip the .deb and the AppImage
        #[arg(long)]
        with_zip: bool,
        /// Build with `cargo --timings` and save it, with the packages, as the "Release build" step of the CI report
        #[arg(long = "report")]
        reported: bool,
    },
    /// A .deb in target/debian (needs cargo-deb)
    Deb {
        #[command(flatten)]
        release: Release,
        /// Also zip the .deb
        #[arg(long)]
        with_zip: bool,
    },
    /// A single-file AppImage in target/appimage
    Appimage {
        #[command(flatten)]
        release: Release,
        /// Also zip the AppImage
        #[arg(long)]
        with_zip: bool,
        /// Build with `cargo --timings` and save it, with the package, as the "Release build" step of the CI report
        #[arg(long = "report")]
        reported: bool,
    },
    /// A Flatpak bundle in target/flatpak (needs flatpak, and appstream-compose)
    Flatpak {
        #[command(flatten)]
        release: Release,
        /// Build with `cargo --timings` and save it, with the package, as the "Release build" step of the CI report
        #[arg(long = "report")]
        reported: bool,
    },
}

fn run(command: Option<Command>) -> tools::Result<()> {
    let Some(command) = command else { return releases::run_task(None) };
    match command {
        Command::Releases(command) => releases::run_task(Some(command)),
        Command::Plan { request, head_ref, sha } => {
            let given = |value: &Option<String>| value.as_deref().filter(|value| !value.is_empty()).map(str::to_string);
            plan::run_task(given(&request).as_deref(), given(&head_ref).as_deref(), &sha)
        }
        Command::NextVersion { request, try_run } => version::print_next_version(&request, try_run),
        Command::ReleaseNotes { version } => changelog::print_notes(&version),
        Command::Build(build) => match build {
            Build::Windows { release: r, clean, skip_installer, with_zip, reported } => {
                windows::run_task(r.fast, r.stable, r.as_version.as_deref(), clean, skip_installer, with_zip, reported)
            }
            Build::Linux { release: r, with_zip, reported } => {
                linux::run_task(r.fast, r.stable, r.as_version.as_deref(), with_zip, reported)
            }
            Build::Deb { release: r, with_zip } => deb::run_task(r.fast, r.stable, r.as_version.as_deref(), with_zip),
            Build::Appimage { release: r, with_zip, reported } => {
                appimage::run_task(r.fast, r.stable, r.as_version.as_deref(), with_zip, reported)
            }
            Build::Flatpak { release: r, reported } => flatpak::run_task(r.fast, r.stable, r.as_version.as_deref(), reported),
        },
        Command::Msi { exe, version, out } => windows::msi_task(&exe, &version, &out),
        Command::ReportBuild { step, tests, coverage } => {
            let tests: Vec<(&str, &std::path::Path)> =
                tests.iter().filter_map(|t| t.split_once('=')).map(|(name, file)| (name, std::path::Path::new(file))).collect();
            report::save(&step, &[], &tests, coverage.as_deref())
        }
        Command::Report { title, dir } => report::run_task(&title, dir),
    }
}

fn main() {
    // as a Cargo subcommand, the arguments start with its name: `cargo-lacet lacet stable`
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == "lacet") {
        args.remove(1);
    }
    if let Err(e) = run(Cli::parse_from(args).command) {
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            // an annotation on the run's page; its newlines escaped
            eprintln!("::error::{}", e.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A"));
        } else {
            eprintln!("error: {e}");
        }
        std::process::exit(1);
    }
}
