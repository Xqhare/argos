#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![expect(
    clippy::struct_excessive_bools,
    clippy::unnecessary_debug_formatting,
    clippy::type_complexity,
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    clippy::assigning_clones,
    clippy::match_like_matches_macro,
    reason = "At some point tackle these"
)]
use athena::text_layouter::TextLayouter;
use eshu::MAX_HELP_TEXT_WIDTH;
use nabu::Array;
use std::{path::PathBuf, process::exit};

use crate::{
    cli::cli,
    env::Environment,
    error::exit_codes::{EXIT_ERR, EXIT_LOCKED},
    error::{ArgosError, ArgosResult},
    repo::continuously_integrate_repo,
};

mod cli;
mod env;
mod error;
mod repo;
mod utils;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut env = Environment::new()?;

    cli(&mut env);

    Ok(())
}

fn write_lockfile(lockfile: &PathBuf) {
    if lockfile.exists() {
        eprintln!(
            "Lockfile found. Another Argos instance may be running or Argos crashed in a previous run.\n\nRemove '{lockfile:#?}' if error persists and you have made sure no other Argos instance is active."
        );
        exit(EXIT_LOCKED)
    } else if let Err(err) = std::fs::write(lockfile, []) {
        eprintln!("Cannot write lockfile. Aborting.\n\nError: {err}");
        exit(EXIT_ERR)
    }
}

fn remove_lockfile(lockfile: &PathBuf) -> bool {
    if let Err(err) = std::fs::remove_file(lockfile) {
        eprintln!(
            "Cannot remove lockfile. Please remove '{lockfile:#?}' manually.\n\nError: {err}"
        );
        false
    } else {
        true
    }
}

fn continuously_integrate(
    env: &mut Environment,
    repos: Array,
    skip_unchanged: bool,
    no_commit: bool,
    steps: Option<&Vec<String>>,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<()> {
    let mut failed_repos: Vec<String> = Vec::new();
    let mut layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH - 1);
    layouter.reserve(128);
    for repo in repos {
        let repo = repo.into_string().ok_or(ArgosError::XffValue(
            "Repo array must contain only strings as children.".to_string(),
        ))?;
        if do_dry {
            layouter.clear();
            dry.push(format!("Integrating '{repo}'\n\n"));
        }
        if !continuously_integrate_repo(
            env,
            &repo,
            &failed_repos,
            skip_unchanged,
            no_commit,
            steps,
            do_dry,
            dry,
        ) {
            failed_repos.push(repo);
        }
        if do_dry {
            layouter.separator();
            dry.push(layouter.render(&env.thoth)?);
        }
    }
    Ok(())
}

fn make_repo_list(env: &mut Environment) -> ArgosResult<Array> {
    read_repo_list(env)
}

fn read_repo_list(env: &mut Environment) -> ArgosResult<Array> {
    mawu::read::json(&env.repo_list_path)?
        .into_object()
        .ok_or(ArgosError::Json("Repo list is not an array".to_string()))?
        .get("repos")
        .ok_or(ArgosError::Json(
            "Repo list is missing repos array".to_string(),
        ))?
        .into_array()
        .ok_or(ArgosError::Json("Repo list is not an array".to_string()))
}
