# cargo lacet

*Lacet*, French for a lace: what you tie before setting off, and the hairpin bends of a mountain road climbed one
at a time, beta after beta, up to the stable release.

Releases and packages of a Rust desktop app on GitHub, from two branches:

- **`next`**: what the next minor brings, released as betas (`3.2.0-beta.1`, `3.2.0-beta.2`…);
- **`main`**: the stable line, changed by pull requests only: a stable release of `next`, or an urgent fix.

`cargo lacet` does the git and GitHub work (branches, pull requests, labels, auto-merge) through git and the
[GitHub CLI](https://cli.github.com); the repository's release workflow builds and publishes. Versions come from
the `v*` tags, the release notes from `CHANGELOG.md`. It packages for Windows (MSI with WiX, portable zip) and
Linux (.deb with cargo-deb, AppImage, Flatpak).

## Install

```console
$ cargo install --git https://github.com/iRed4321/lacet cargo-lacet --locked
```

Cargo then runs it as `cargo lacet`. In GitHub Actions, the `setup` action puts a release's binary on the PATH
(Linux and Windows), refused unless its build attestation shows this repository's release workflow made it:

```yaml
- uses: iRed4321/lacet/setup@v0.1.0
  with:
    version: v0.1.0
```

The workflows then run `cargo-lacet <command>`. Each release has the binaries' `SHA256SUMS` too.

## Commands

| Command | Run on | Does |
|---|---|---|
| `cargo lacet` / `beta` | `next` | brings in `main`, pushes `next` and requests its next beta (`release/<request>` branch) |
| `beta --minor` / `--major` | `next`, no betas under way | starts the betas of the next minor or major |
| `stable` | `next` | names `## Unreleased` after the version, merges `next` into `main` by a pull request (`stable/<version>`) |
| `stable --minor` / `--major` | `next`, no betas under way | the same, as the next minor or major at once |
| `start-fix <name>` | anywhere | stashes the changes, makes `fix/<name>` from `main` with a draft pull request |
| `fix` | `fix/<name>` | rebases it on `main`, names the changelog section, squashes it into `main` once its checks pass |
| `try` | any branch | runs the release workflow with `request=try`, downloads its `package-*` artifacts into `target/try/` |
| `sync` | `next` | brings in `main` (resolving `CHANGELOG.md` and `Cargo.lock` conflicts), pushes `next` |
| `status` | anywhere | the latest releases, what `next` and `main` lack, the open pull requests, the runs under way |
| `setup` | once | auto-merge, the `release` label, `next`, the rulesets of `main` and `next` |
| `deps-release` | dependencies workflow | releases the dependency updates merged into `main` as a fix, with their changelog lines |
| `plan --sha <commit> [--request <input>] [--head-ref <branch>]` | release workflow | what the run releases: outputs `sha`, `version`, `try` |
| `next-version <request> [--try <run>]` | anywhere | the version a request releases |
| `release-notes <version>` | anywhere | the `## <version>` section of `CHANGELOG.md` |
| `build windows\|linux\|deb\|appimage\|flatpak` | Windows / Linux | the packages, in `target/<kind>/` |
| `msi --exe <file> --version <v> --out <file>` | Windows | the MSI around any executable (a stand-in app, to try the installer) |
| `report-build <step>` / `report <title>` | CI | build times, test results and coverage, merged into one job summary |

`build` builds the latest release tag (checked out, then put back) unless given `--fast` (the working tree, in a
`fast` profile the workspace defines), `--as-version <v>` (the working tree as that version, what the workflow
does) or `--stable` (the latest stable tag).

## `lacet.toml`

At the repository root (found from the current folder upwards):

```toml
# the package released: its version is the release's, its binary the one packaged
package = "myapp"
# bin = "myapp"          # the binary, when not named after the package
# name = "MyApp"         # the start of the packages' file names (MyApp-1.2.0-x64.msi), the package's by default

[github]
# workflow = "release.yml"                      # the release workflow
checks = ["Lint", "Test"]                       # the checks a pull request into main must pass (`setup`)
token = "RELEASE_TOKEN"                         # the secret the dependencies workflow pushes with (`setup` checks it)

[linux]                                         # AppImage and Flatpak
desktop = "resources/myapp.desktop"             # Icon= and StartupWMClass= are the binary's name
icon = "resources/icon.png"                     # 256×256
icon-svg = "resources/icon.svg"

[flatpak]                                       # `build linux` makes the Flatpak only with an id
id = "io.github.owner.MyApp"
runtime = "26.08"                               # org.freedesktop.Platform
metainfo = "resources/myapp.metainfo.xml"       # its <releases/> gets the version built
permissions = ["--share=network", "--share=ipc", "--socket=wayland", "--socket=fallback-x11"]

[windows]
wxs = "resources/myapp.wxs"                     # gets -d Version (MSI x.y.z.n), FullVersion and ExePath
# portable-file = "portable"                    # an empty file beside the exe in the portable zip
```

The .deb is laid out by the package's `[package.metadata.deb]` table (cargo-deb). The package's `Cargo.toml` holds
a plain `version = "…"` line, written at the release's version for the build only (with `Cargo.lock`), then put back.

## What the repository provides

- `CHANGELOG.md` with a `## Unreleased` section (`### Added`, `### Changed`, `### Fixes`…); `stable` and `fix` rename
  it `## <version> - <date>`, which becomes the release notes.
- A release workflow (`github.workflow`) started by a push to `release/*`, the merge of a pull request labeled
  `release` into `main`, and by hand with a `request` input (`try` or `beta`). Its first job runs `cargo lacet plan`;
  its jobs build with `cargo lacet build … --as-version "$VERSION"`, upload the packages as `package-*` artifacts, then
  tag the commit and create the GitHub release; for a push, it deletes the `release/*` branch at the end.
- For `deps-release`: a dependencies workflow (Renovate) running it after each merge into `main`, with `cargo-audit`
  installed, and `sync` after each release from `main`.

## License

MIT
