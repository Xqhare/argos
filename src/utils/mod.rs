pub mod git;

use std::time::Duration;

use athena::{
    sorting::kahns_managed,
    system::{get_gid, get_uid},
};
use nabu::{Array, XffValue};

use crate::{
    env::{Environment, RepoEnvironment},
    error::{ArgosError, ArgosResult},
    utils::git::latest_git_hash,
};

/// Takes a byte_size and transforms it into an appropriate scale for display.
pub fn cast_size_in_bytes_up(byte_size: u64) -> String {
    const KB: u64 = 1000;
    const MB: u64 = KB * 1000;
    const GB: u64 = MB * 1000;
    if byte_size < KB {
        format!("{byte_size} Bytes")
    } else if byte_size < MB {
        let byte_size = (byte_size as f64) / (KB as f64);
        format!("{byte_size:.1} Kilobytes")
    } else if byte_size < GB {
        let byte_size = (byte_size as f64) / (MB as f64);
        format!("{byte_size:.1} Megabytes")
    } else {
        let byte_size = (byte_size as f64) / (GB as f64);
        format!("{byte_size:.1} Gigabytes")
    }
}
/// Takes in a list of repositories and returns a list sorted by their dependencies. First element
/// is required by later elements
pub fn sort_repo_list(repo_list: &Array, env: &Environment) -> ArgosResult<Array> {
    let mut repo_owned_dependency_list: Vec<(String, Vec<String>)> = Vec::new();
    for repo in repo_list {
        let repo = repo.into_string().ok_or(ArgosError::XffValue(
            "Repo array must contain only strings as children.".to_string(),
        ))?;
        let repo_env = RepoEnvironment::new(&repo, env)?;
        let mut dependencies = Vec::new();
        if repo_env.repo_advanced_config_path.exists() {
            let config_data = mawu::read::json(&repo_env.repo_advanced_config_path)
                .map_err(|e| ArgosError::Xff(e.to_string()))?
                .into_object()
                .ok_or(ArgosError::XffValue(
                    "Repo config must be an object.".to_string(),
                ))?;
            if let Some(x) = config_data.get("requires") {
                if let Some(x) = x.into_array() {
                    for dependency in x {
                        let tmp = dependency.into_string().ok_or(ArgosError::XffValue(
                            "Dependencies must be strings.".to_string(),
                        ))?;
                        dependencies.push(tmp);
                    }
                } else {
                    return Err(ArgosError::XffValue(
                        "Dependencies must be an array.".to_string(),
                    ));
                }
            }
        }
        repo_owned_dependency_list.push((repo, dependencies));
    }

    match kahns_managed(&repo_owned_dependency_list) {
        Ok(x) => {
            let out = x
                .iter()
                .map(|x: &String| XffValue::from(x.clone()))
                .collect();
            Ok(out)
        }
        Err(e) => Err(ArgosError::Xff(e)),
    }
}

pub fn was_updated(repo_env: &RepoEnvironment) -> ArgosResult<bool> {
    let latest_hash = latest_git_hash(&repo_env.repo_path)?;
    let repo_metadata = match nabu::serde::read(&repo_env.repo_tracking_xff) {
        Ok(xff) => {
            if xff.is_object() {
                xff.into_object().unwrap()
            } else {
                return Err(ArgosError::XffValue(
                    "Repo metadata XFF must be an object.".to_string(),
                ));
            }
        }
        // A brand-new repo that fails on its first run gets permanently stuck if I return
        // an error -> Just try and integrate it
        Err(_) => return Ok(true),
    };
    let previous_hash = match repo_metadata.get("hash") {
        Some(x) => match x.as_string() {
            Some(x) => x,
            None => {
                return Err(ArgosError::XffValue("Hash must be a string.".to_string()));
            }
        },
        None => {
            // A brand-new, but failing repo can get stuck here too.
            return Ok(true);
        }
    };
    let mut overwrite = false;
    if let Some(date) = repo_metadata.get("last_run") {
        let last_run = {
            let tmp = match date.into_unix_timestamp() {
                Some(x) => x,
                None => {
                    return Err(ArgosError::XffValue(
                        "Last run must be a unix timestamp.".to_string(),
                    ));
                }
            };
            horae::Utc::from_timestamp(tmp)
        };
        // To spread the repo integration out over time if nothing has been committed
        // License and Cargo update should trigger every once in a while
        let now = horae::Utc::now();
        // Some maths: short name 4 letters, minimum byte = ASCII space, 32 = 4*32 = 128
        // Same letter, max ASCII tide, 126 = 4*126 = 504
        // 10 letters, min byte = 10*32 = 320
        // 10 letters, max byte = 10*126 = 1260
        //
        // BUT: as soon as we leave ASCII space, the sums can get stupidly large, use an emoticon
        // in the name and that alone can reach into the thousands
        let salt: u64 = repo_env.repo.as_bytes().iter().map(|x| *x as u64).sum();
        let mut spreadder_mins: u64 = (60 * 24 * 7) + salt;
        // Capped to 15k minutes ~ 10.5 days; Floor at 7.5k minutes ~ 5.25 days
        if spreadder_mins > 15000 {
            let tmp = spreadder_mins % 15000;
            if tmp < 7_500 {
                // Worst case: 7_499 + 7_500 = 14_999 ~ 10.5 days | 0 + 7_500 = 7_500 ~ 5.25 days
                spreadder_mins = tmp + 7_500;
            } else {
                spreadder_mins = tmp;
            }
        }
        if last_run + Duration::from_mins(spreadder_mins) <= now {
            overwrite = true;
        }
    } else {
        overwrite = true;
    }
    if &latest_hash == previous_hash && !overwrite {
        return Ok(false);
    }
    Ok(true)
}

/// Recursively calculates the size of a directory in bytes
pub fn get_dir_size(path: &std::path::Path) -> std::io::Result<u64> {
    let mut size = 0;
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                size += get_dir_size(&path)?;
            } else {
                size += entry.metadata()?.len();
            }
        }
    }
    Ok(size)
}

pub fn validate_git_root(root: &str) -> bool {
    let is_user_at_host = {
        let mut tmp_iter = root.split(':');
        if let Some(split) = tmp_iter.next() {
            if split.contains('@') { true } else { false }
        } else {
            false
        }
    };
    if root.starts_with("ssh://")
        || root.starts_with("https://")
        || root.starts_with("http://")
        || is_user_at_host
    {
        true
    } else {
        false
    }
}

pub fn read_all_succeeded(repo_env: &RepoEnvironment) -> ArgosResult<bool> {
    nabu::serde::read(&repo_env.repo_tracking_xff)
        .map_err(|err| ArgosError::Xff(err.to_string()))?
        .as_object()
        .ok_or(ArgosError::XffValue(
            "Repo metadata XFF must be an object.".to_string(),
        ))?
        .get("all_succeeded")
        .ok_or(ArgosError::XffValue(
            "Repo metadata object must contain key 'all_succeeded'.".to_string(),
        ))?
        .into_boolean()
        .ok_or(ArgosError::XffValue(
            "Repo metadata object key 'all_succeeded' stores not a boolean!".to_string(),
        ))
}

/// Gets the uid and gid of the current user
///
/// Returns a string of the form `{uid}:{gid}`
#[allow(clippy::similar_names)]
pub fn get_uid_gid() -> ArgosResult<String> {
    let output = format!("{}:{}", get_uid(), get_gid());
    Ok(output)
}
