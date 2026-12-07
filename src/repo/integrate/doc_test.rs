use crate::{
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
    repo::{
        config::RepoConfig,
        integrate::{get_repo_args, run_cargo_cmd},
    },
};

/// Runs `cargo test --doc` on a repo
///
/// # Arguments
/// * `env` - Environment
/// * `repo_env` - Repo environment
/// * `repo_config` - Repo config
///
/// # Returns
/// Returns a boolean indicating if the `doc_test` was successful and a string containing the output
pub fn doc_test_repo(
    env: &mut Environment,
    repo_env: &RepoEnvironment,
    repo_config: &RepoConfig,
    do_dry: bool,
    dry: &mut Vec<String>,
) -> ArgosResult<(bool, String)> {
    let mut args = get_repo_args(repo_config, "doc-test");

    if args.contains(&"--doc".to_string()) {
        if args[0] != "--doc" {
            let doc_pos = args.iter().position(|x| x == "--doc");
            if let Some(index) = doc_pos {
                args.remove(index);
            }
            args.insert(0, "--doc".to_string());
        }
    } else {
        args.insert(0, "--doc".to_string());
    }

    if do_dry {
        dry.push("Step 'doc-test' is translated into a 'cargo test' call.".to_string());
        dry.push(format!(
            "> Argos would now run 'cargo test' with the arguments '{args:#?}'."
        ));
        Ok((
            true,
            "Command not run; '--dry-run' passed in, skipping all execution.".to_string(),
        ))
    } else {
        run_cargo_cmd(env, repo_env, repo_config, "test", "doc-test", args)
    }
}
