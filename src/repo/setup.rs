use crate::{
    env::RepoEnvironment,
    error::ArgosResult,
    utils::{
        git::{git_clone, git_pull},
        was_updated,
    },
};

/// Sets up a new or existing repo
///
/// # Arguments
/// * `repo` - Repo name
/// * `env` - Environment
///
/// # Returns
/// Returns a boolean indicating if the repo was updated
pub fn setup_repo(
    repo_env: &RepoEnvironment,
    skip_unchanged: bool,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<bool> {
    if do_dry {
        dry.push(format!("Setting up repo '{}'.", repo_env.repo));
    };
    if repo_env.repo_path.join(".git").exists() {
        if do_dry {
            dry.push("Repo exists locally.".to_string());
        };
        if skip_unchanged && !was_updated(repo_env)? {
            if do_dry {
                dry.push("No changes to repo detected (Git hash is the same).\n'--skip-unchanged' flag set, skipping repo.".to_string());
            }
            return Ok(false);
        }
        if do_dry {
            dry.push("Repo changes detected (Git hash changed).".to_string());
            dry.push(format!(
                "> Argos would now pull the changes from: '{:#?}'",
                repo_env.repo_path
            ));
        } else {
            git_pull(&repo_env.repo_path)?;
        }
    } else {
        if do_dry {
            dry.push("Repo not set up locally.".to_string());
            dry.push(format!(
                "> Argos would now clone the repo from: '{:#?}'",
                repo_env.repo_path
            ));
        } else {
            let _ = git_clone(&repo_env.repo_git_url, &repo_env.repo_path)?;
        }
    };
    if do_dry {
        dry.push("Setting up repo OK.".to_string());
    }
    Ok(true)
}
