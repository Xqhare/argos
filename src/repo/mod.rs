use crate::{
    env::{Environment, RepoEnvironment},
    repo::{
        integrate::{integrate_repo, save_failed_integration},
        setup::setup_repo,
    },
    utils::read_all_succeeded,
};

mod config;
mod integrate;
mod setup;

/// Continuously integrates a repo
///
/// Returns false if the integration of a repo failed
pub fn continuously_integrate_repo(
    env: &mut Environment,
    repo: &str,
    failed_repos: &[String],
    skip_unchanged: bool,
    no_commit: bool,
    steps: &Option<Vec<String>>,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> bool {
    let repo_env = match RepoEnvironment::new(repo, env) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Failed to create repo environment for {repo}: {e}");
            return false;
        }
    };
    match setup_repo(&repo_env, skip_unchanged, do_dry, dry) {
        Ok(was_updated) => {
            if !was_updated {
                match read_all_succeeded(&repo_env) {
                    Ok(b) => {
                        if do_dry {
                            let mut string = "Repo was not updated.".to_string();
                            if b {
                                string.push_str("Previous pass successful.");
                            } else {
                                string.push_str("Previous pass failed.");
                            }
                            string.push_str("Integrating repo done.");
                            dry.push(string);
                        }
                        return b;
                    }
                    Err(e) => {
                        if do_dry {
                            dry.push(format!("> Error encounterd. Argos would now update the on disc status of this repo to: 'all_succeeded = false' and persist the underlying error message into the file {:#?}", &repo_env.repo_tracking_xff));
                            dry.push(format!("Error: {e}"));
                        } else {
                            let _ = save_failed_integration(&repo_env, &e.to_string(), env);
                        }
                        return false;
                    }
                }
            }
        }
        Err(e) => {
            if do_dry {
                dry.push(format!("> Error encounterd. Argos would now update the on disc status of this repo to: 'all_succeeded = false' and persist the underlying error message into the file {:#?}", &repo_env.repo_tracking_xff));
                dry.push(format!("Error: {e}"));
            } else {
                let _ = save_failed_integration(&repo_env, &e.to_string(), env);
            }
            return false;
        }
    };
    let repo_config = match config::RepoConfig::new(&repo_env, do_dry, dry, steps) {
        Ok(c) => c,
        Err(e) => {
            if do_dry {
                dry.push(format!("> Error encounterd. Argos would now update the on disc status of this repo to: 'all_succeeded = false' and persist the underlying error message into the file {:#?}", &repo_env.repo_tracking_xff));
                dry.push(format!("Error: {e}"));
            } else {
                let _ = save_failed_integration(&repo_env, &e.to_string(), env);
            }
            return false;
        }
    };
    match integrate_repo(
        env,
        &repo_env,
        &repo_config,
        failed_repos,
        do_dry,
        dry,
        no_commit,
    ) {
        Ok(success) => {
            if !success {
                return false;
            }
        }
        Err(e) => {
            if do_dry {
                dry.push(format!("> Error encounterd. Argos would now update the on disc status of this repo to: 'all_succeeded = false' and persist the underlying error message into the file {:#?}", &repo_env.repo_tracking_xff));
                dry.push(format!("Error: {e}"));
            } else {
                let _ = save_failed_integration(&repo_env, &e.to_string(), env);
            }
            return false;
        }
    }

    true
}
