//! `cargo lacet plan`, the release workflow's first step: what its run releases, from the event that started
//! it. A beta pushed as `release/<request>`, a `fix/` or `stable/<version>` pull request merged into main,
//! or a try build started by hand; written as the step's outputs `sha`, `version` and `try`.

use crate::config::project;
use crate::tools::{Result, git_ok, summary};
use crate::version::planned_version;

/// The environment variable GitHub Actions sets, or an error naming it.
fn env(name: &str) -> Result<String> {
    std::env::var(name).map_err(|_| format!("{name} isn't set: `plan` runs in a GitHub Actions workflow"))
}

/// `request`: the `workflow_dispatch` input (`try` or `beta`); `head_ref`: the pull request's branch;
/// `sha`: the commit released (a pull request's merge commit).
pub fn run_task(request: Option<&str>, head_ref: Option<&str>, sha: &str) -> Result<()> {
    let (event, branch) = (env("GITHUB_EVENT_NAME")?, env("GITHUB_REF_NAME")?);
    let mut try_build = false;
    let request = match event.as_str() {
        "push" => branch.strip_prefix("release/").ok_or_else(|| format!("{branch} is not a release/<request> branch"))?.to_string(),
        "pull_request" => match head_ref.unwrap_or_default() {
            head if head.starts_with("fix/") => "fix".to_string(),
            head if head.starts_with("stable/") => head["stable/".len()..].to_string(),
            head => return Err(format!("{head} is neither a fix/ nor a stable/ branch: only those are released")),
        },
        "workflow_dispatch" if request == Some("try") => {
            // built as what it leads to: a fix of the stable, or next's next beta
            try_build = true;
            if branch.starts_with("fix/") || branch == "main" { "fix" } else { "beta" }.to_string()
        }
        "workflow_dispatch" if branch == "next" => "beta".to_string(),
        "workflow_dispatch" => return Err(format!("betas are released from next, not {branch}")),
        _ => return Err(format!("a release starts from a push, a pull request or by hand, not a {event} event")),
    };
    if event == "push" {
        if !request.starts_with("beta") {
            return Err(format!("release/{request}: only betas are requested by a branch, stable releases and fixes by pull requests"));
        }
        if !git_ok(&project()?.root, &["merge-base", "--is-ancestor", sha, "origin/next"]) {
            return Err(format!("{sha} is not on next: betas are released from next"));
        }
    }
    let run = if try_build { Some(env("GITHUB_RUN_NUMBER")?.parse::<u64>().map_err(|e| format!("GITHUB_RUN_NUMBER: {e}"))?) } else { None };
    let version = planned_version(&request, run)?;
    if try_build {
        summary(&format!("Try build of {branch} as {version}, from {sha}"))?;
    } else {
        summary(&format!("Releasing {version} from {sha}"))?;
    }
    println!("{} {version} from {sha}", if try_build { "Try build of" } else { "Releasing" });
    let outputs = format!("sha={sha}\nversion={version}\ntry={try_build}\n");
    let path = env("GITHUB_OUTPUT")?;
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open(path).map_err(|e| format!("GITHUB_OUTPUT: {e}"))?;
    std::io::Write::write_all(&mut file, outputs.as_bytes()).map_err(|e| format!("GITHUB_OUTPUT: {e}"))
}
