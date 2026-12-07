use crate::{
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
    repo::{
        config::RepoConfig,
        integrate::{get_repo_args, run_cargo_cmd},
    },
};

/// Runs `cargo update` on a repo
///
/// # Arguments
/// * `env` - Environment
/// * `repo_env` - Repo environment
/// * `repo_config` - Repo config
///
/// # Returns
/// Returns a boolean indicating if the updating was successful and a string containing the output
pub fn update_repo(
    env: &mut Environment,
    repo_env: &RepoEnvironment,
    repo_config: &RepoConfig,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<(bool, String)> {
    let args = get_repo_args(repo_config, "update");
    if do_dry {
        dry.push(format!(
            "> Argos would now run 'cargo update' with the arguments '{args:#?}'."
        ));
        Ok((
            true,
            "Command not run; '--dry-run' passed in, skipping all execution.".to_string(),
        ))
    } else {
        run_cargo_cmd(env, repo_env, repo_config, "update", "update", args)
    }
}
