use crate::{
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
    repo::{
        config::RepoConfig,
        integrate::{get_repo_args, run_cargo_cmd},
    },
};

/// Runs `cargo doc --no-deps` on a repo
///
/// # Arguments
/// * `env` - Environment
/// * `repo_env` - Repo environment
/// * `repo_config` - Repo config
///
/// # Returns
/// Returns a boolean indicating if the doc was successful and a string containing the output
pub fn doc_repo(
    env: &mut Environment,
    repo_env: &RepoEnvironment,
    repo_config: &RepoConfig,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<(bool, String)> {
    let mut args = get_repo_args(repo_config, "doc");

    if !args.contains(&"--no-deps".to_string()) {
        args.push("--no-deps".to_string());
    }

    if do_dry {
        dry.push(format!(
            "> Argos would now run 'cargo doc' with the arguments '{args:#?}'."
        ));
        Ok((
            true,
            "Command not run; '--dry-run' passed in, skipping all execution.".to_string(),
        ))
    } else {
        run_cargo_cmd(env, repo_env, repo_config, "doc", "doc", args)
    }
}
