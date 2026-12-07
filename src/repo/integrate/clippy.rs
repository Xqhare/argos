use crate::{
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
    repo::{
        config::RepoConfig,
        integrate::{get_repo_args, run_cargo_cmd},
    },
};

/// Runs `cargo clippy` on a repo
///
/// If possible, also runs `cargo clippy --fix`
///
/// # Arguments
/// * `env` - Environment
/// * `repo_env` - Repo environment
/// * `repo_config` - Repo config
///
/// # Returns
/// Returns a boolean indicating if the clippy was successful and a string containing the output
pub fn clippy_repo(
    env: &mut Environment,
    repo_env: &RepoEnvironment,
    repo_config: &RepoConfig,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<(bool, String)> {
    let mut args = get_repo_args(repo_config, "clippy");

    // Ensure --fix is the first argument
    if let Some(pos) = args.iter().position(|x| x == "--fix") {
        args.remove(pos);
    }
    args.insert(0, "--fix".to_string());

    if !args.contains(&"--".to_string()) {
        args.push("--".to_string());
    }

    args.push("-W".to_string());
    args.push("clippy::all".to_string());
    args.push("-W".to_string());
    args.push("clippy::pedantic".to_string());
    args.push("--allow-dirty".to_string());

    if do_dry {
        dry.push(format!(
            "> Argos would now run 'cargo clippy' with the arguments '{args:#?}'."
        ));
        Ok((
            true,
            "Command not run; '--dry-run' passed in, skipping all execution.".to_string(),
        ))
    } else {
        run_cargo_cmd(env, repo_env, repo_config, "clippy", "clippy", args)
    }
}
