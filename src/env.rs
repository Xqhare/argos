use std::collections::HashSet;
use std::fs::create_dir_all;
use std::path::PathBuf;

use crate::{
    error::{ArgosError, ArgosResult},
    utils::validate_git_root,
};
use areia::BaseDirs;
use athena::text_layouter::TextLayouter;
use eshu::MAX_HELP_TEXT_WIDTH;
use nabu::{Array, Object, XffValue};
use thoth::Thoth;

// I assume a correctly set up git config
const GIT_ROOT_URL: &str = "ssh://git@serverle:2222/Xqhare/";

pub struct RepoEnvironment {
    pub repo: String,
    pub repo_git_url: String,
    pub repo_path: PathBuf,
    pub repo_tracking_xff: PathBuf,
    pub repo_tracking_json: PathBuf,
    pub repo_history_dir: PathBuf,
    pub repo_config_dir_path: PathBuf,
    pub repo_basic_config_path: PathBuf,
    pub repo_advanced_config_path: PathBuf,
}

impl RepoEnvironment {
    pub fn new(repo: &str, env: &Environment) -> ArgosResult<RepoEnvironment> {
        let repo_git_url = if validate_git_root(&env.git_root_url) {
            if env.git_root_url.ends_with('/') {
                format!("{}{}.git", env.git_root_url, repo)
            } else {
                format!("{}/{}.git", env.git_root_url, repo)
            }
        } else {
            return Err(ArgosError::Environment(format!(
                "Provided url invalid.\nSupported formats:\n- ssh://\n- https://\n- http://\n- user@host:\n\nGot: '{}'",
                env.git_root_url
            )));
        };
        let repo_path = env.argos_root_path.join(repo);
        let repo_tracking_xff = env.argos_repo_tracking_path.join(format!("{repo}.xff"));
        let repo_tracking_json = env.argos_repo_tracking_path.join(format!("{repo}.json"));
        let repo_history_dir = env.argos_repo_tracking_path.join(repo);
        let repo_config_dir_path = repo_path.join("ArgosCI");
        let repo_basic_config_path = repo_config_dir_path.join("argos.json");
        let repo_advanced_config_path = repo_config_dir_path.join("config.json");

        // Ensure history directory exists
        create_dir_all(&repo_history_dir).map_err(|e| {
            ArgosError::Environment(format!(
                "Failed to create history directory for {repo}: {e}"
            ))
        })?;

        Ok(RepoEnvironment {
            repo: repo.to_string(),
            repo_git_url,
            repo_path,
            repo_tracking_xff,
            repo_tracking_json,
            repo_history_dir,
            repo_config_dir_path,
            repo_basic_config_path,
            repo_advanced_config_path,
        })
    }
}

pub struct Environment {
    pub git_root_url: String,
    pub argos_root_path: PathBuf,
    pub repo_list_path: PathBuf,
    pub argos_repo_tracking_path: PathBuf,
    pub argos_cargo_cache_path: PathBuf,
    pub argos_cargo_registry_path: PathBuf,
    pub argos_cargo_git_path: PathBuf,
    pub default_dockerfile_path: PathBuf,
    pub docker_empty_context_path: PathBuf,
    pub built_images: HashSet<String>,
    pub lockfile: PathBuf,
    pub thoth: Thoth,
    pub layouter: TextLayouter,
}

impl Environment {
    pub fn new() -> ArgosResult<Environment> {
        let base_dirs = BaseDirs::new()
            .map_err(|e| ArgosError::Environment(format!("Failed to get base directories: {e}")))?;
        let argos_data_path = base_dirs.data_dir().clone();
        let argos_root_path = argos_data_path.join("argos");
        let argos_repo_tracking_path = argos_root_path.join("repo_tracking");
        let argos_cargo_cache_path = argos_root_path.join("cargo_cache");
        let argos_cargo_registry_path = argos_cargo_cache_path.join("registry");
        let argos_cargo_git_path = argos_cargo_cache_path.join("git");
        let default_dockerfile_path = argos_root_path.join("Dockerfile.default");
        let docker_empty_context_path = argos_root_path.join("docker_context");

        // Ensure root, tracking, cache and empty docker context directories exist
        create_dir_all(&argos_root_path).map_err(|e| {
            ArgosError::Environment(format!("Failed to create argos root directory: {e}"))
        })?;
        create_dir_all(&argos_repo_tracking_path).map_err(|e| {
            ArgosError::Environment(format!("Failed to create repo tracking directory: {e}"))
        })?;
        create_dir_all(&argos_cargo_cache_path).map_err(|e| {
            ArgosError::Environment(format!("Failed to create cargo cache directory: {e}"))
        })?;
        create_dir_all(&argos_cargo_registry_path).map_err(|e| {
            ArgosError::Environment(format!("Failed to create cargo registry directory: {e}"))
        })?;
        create_dir_all(&argos_cargo_git_path).map_err(|e| {
            ArgosError::Environment(format!("Failed to create cargo git directory: {e}"))
        })?;
        create_dir_all(&docker_empty_context_path).map_err(|e| {
            ArgosError::Environment(format!(
                "Failed to create empty docker context directory: {e}"
            ))
        })?;

        let repo_list_path = {
            let out = argos_root_path.join("repo_list.json");
            if !out.exists() {
                let mut default_obj = Object::new();
                default_obj.insert("git_root", XffValue::from(GIT_ROOT_URL));
                default_obj.insert("repos", XffValue::from(Array::new()));
                mawu::write_pretty(&out, XffValue::from(default_obj), 2).map_err(|e| {
                    ArgosError::Environment(format!("Failed to create default repo list: {e}"))
                })?;
            }
            out
        };

        // Create default Dockerfile if it doesn't exist
        if !default_dockerfile_path.exists() {
            let default_content = "# Default Argos Dockerfile\n\
                                   # This file is used as a template and fallback for repositories\n\
                                   # that do not provide their own ArgosCI/Dockerfile.\n\n\
                                   FROM rust:latest\n\n\
                                   # Install clippy and rustfmt\n\
                                   RUN rustup component add clippy rustfmt\n\n\
                                   # Set up a working directory\n\
                                   WORKDIR /app\n\n\
                                   # The actual command (cargo ...) is passed via docker run\n";
            std::fs::write(&default_dockerfile_path, default_content).map_err(|e| {
                ArgosError::Environment(format!("Failed to create default Dockerfile: {e}"))
            })?;
        }

        let mut layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH - 1);
        layouter.reserve(32);
        let thoth = Thoth::new()
            .map_err(|err| ArgosError::SetupProcess(format!("Cannot initalise 'Thoth': {err}")))?;
        let lockfile = argos_root_path.clone().join("lockfile.lock");
        let repo_list = mawu::read::json(&repo_list_path)?
            .into_object()
            .ok_or(ArgosError::Json("Repo list is not an array".to_string()))?;
        // Providing a git_root is optional
        let git_root_url = if let Some(git_root) = repo_list.get("git_root") {
            git_root.into_string().ok_or(ArgosError::XffValue(
                "Supplied git root must be a string".to_string(),
            ))?
        } else {
            GIT_ROOT_URL.to_string()
        };
        Ok(Environment {
            git_root_url,
            repo_list_path,
            argos_repo_tracking_path,
            argos_root_path,
            argos_cargo_cache_path,
            argos_cargo_registry_path,
            argos_cargo_git_path,
            default_dockerfile_path,
            docker_empty_context_path,
            built_images: HashSet::new(),
            layouter,
            thoth,
            lockfile,
        })
    }
}
