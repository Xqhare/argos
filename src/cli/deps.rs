use std::fs::read_to_string;

use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag};
use nabu::Array;
use thoth::Thoth;

use crate::{
    cli::{eprint_and_exit, flags::deps_flags, get_repo_list_or_projects},
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
    read_repo_list,
    utils::sort_repo_list,
};

pub fn cli_deps<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    let projects = get_repo_list_or_projects(cli, env);
    let kahns = match sort_repo_list(&projects, env) {
        Ok(kahn) => kahn,
        Err(err) => {
            eprint_and_exit(format!("Cannot sort projects.\nError: '{err:#?}'"), env);
            unreachable!("above fn exits")
        }
    };
    let buckets = match make_all_buckets(&kahns, env) {
        Ok(buckets) => buckets,
        Err(err) => {
            eprint_and_exit(format!("Cannot make buckets.\nError: '{err:#?}'"), env);
            unreachable!("above fn exits")
        }
    };
    let missing_only = cli.is_flag_entered("missing");
    match make_final_output(buckets, env, missing_only) {
        Ok(out) => println!("{out}"),
        Err(err) => {
            eprint_and_exit(format!("Cannot generate output.\nError: '{err:#?}'"), env);
        }
    }
}

fn make_final_output(
    buckets: Vec<(String, Vec<String>, Vec<String>)>,
    env: &mut Environment,
    missing_only: bool,
) -> ArgosResult<String> {
    let all_tracked: Vec<String> = read_repo_list(env)?
        .iter()
        .map(|entry| entry.to_string())
        .collect();
    let layouter = &mut env.layouter;
    let mut all_git_untracked: Vec<String> = Vec::with_capacity(8);
    for project in buckets {
        layouter.clear();
        layouter.header(format!("{}", project.0));
        if !project.1.is_empty() {
            layouter.blank_line();
            layouter.header_with_depth("Git dependencies", 2);
            layouter.blank_line();
        }
        let mut tracked = Vec::with_capacity(8);
        let mut untracked = Vec::with_capacity(8);
        for git in project.1 {
            if all_tracked.contains(&git) {
                tracked.push(git);
            } else {
                untracked.push(git);
            }
        }
        if !tracked.is_empty() && !missing_only {
            layouter.line("Dependencies tracked by Argos:");
            layouter.list(|list| {
                for entry in &tracked {
                    list.list_member(entry);
                }
            });
        }
        if !untracked.is_empty() {
            layouter.line("Dependencies not tracked by Argos:");
            layouter.list(|list| {
                for entry in &untracked {
                    list.list_member(entry);
                }
            });
        }
        all_git_untracked.extend(untracked.clone());
        if !project.2.is_empty() {
            layouter.blank_line();
            layouter.header_with_depth("Crate.io dependencies", 2);
            layouter.blank_line();
        }
        for a_crate in project.2 {
            if all_tracked.contains(&a_crate) {
                tracked.push(a_crate);
            } else {
                untracked.push(a_crate);
            }
        }
        if !tracked.is_empty() && !missing_only {
            layouter.line("Dependencies tracked by Argos:");
            layouter.list(|list| {
                for entry in &tracked {
                    list.list_member(entry);
                }
            });
        }
        if !untracked.is_empty() {
            layouter.line("Dependencies not tracked by Argos:");
            layouter.list(|list| {
                for entry in &untracked {
                    list.list_member(entry);
                }
            });
        }
    }
    if !all_git_untracked.is_empty() {
        let mut tmp_str = "argos config track -p".to_string();
        for git_untracked in all_git_untracked {
            tmp_str.push(' ');
            tmp_str.push_str(&git_untracked);
        }
        layouter.blank_line()
            .line("To add all untracked git repositories use the command below. This assumes all git repositories to be part of your configured git-root.")
            .blank_line()
            .line(tmp_str);
    }
    Ok(layouter.render(&env.thoth).expect("Invalid utf"))
}

fn make_all_buckets(
    sorted_repo_list: &Array,
    env: &Environment,
) -> ArgosResult<Vec<(String, Vec<String>, Vec<String>)>> {
    let mut out = Vec::with_capacity(sorted_repo_list.len());
    for repo in sorted_repo_list {
        out.push(make_project_buckets(&repo.to_string(), env)?);
    }
    Ok(out)
}

fn make_project_buckets(
    repo: &str,
    env: &Environment,
) -> ArgosResult<(String, Vec<String>, Vec<String>)> {
    let repo_env = RepoEnvironment::new(repo, env)?;
    let cargo = repo_env.repo_path.join("Cargo.toml");
    if cargo.exists() {
        let tmp = match read_to_string(&cargo) {
            Ok(data) => data,
            Err(err) => {
                println!(
                    "Encountered error trying to read {cargo:#?}, skipping project.\nError: {err:#?}"
                );
                return Ok((repo.to_string(), vec![], vec![]));
            }
        };
        let mut gits = Vec::with_capacity(8);
        let mut crates = Vec::with_capacity(8);
        let mut skip_to_deps = true;
        for line in tmp.lines() {
            let line = line.trim();
            if skip_to_deps {
                if line == "[dependencies]" {
                    skip_to_deps = false;
                }
            } else {
                if line.starts_with('[') {
                    break;
                }
                if line.contains(" = { git = \"") {
                    let name = line.split('=').next().expect("Must contain =");
                    let name = name.trim();
                    gits.push(name.to_string());
                } else if line.contains(" = \"") {
                    let (name, ver) = line.split_once('=').expect("Must contain =");
                    let ver = ver.trim().trim_matches('\"').trim();
                    let name = name.trim();
                    if ver
                        .chars()
                        .all(|char| char.is_ascii_digit() || char == '.' || char == '*')
                    {
                        crates.push(name.to_string());
                    }
                }
            }
        }
        Ok((repo.to_string(), gits, crates))
    } else {
        Ok((repo.to_string(), vec![], vec![]))
    }
}

pub struct Deps {
    flags: Vec<CliFlag>,
    about: String,
}

impl Deps {
    pub fn new(env: &mut Environment) -> Deps {
        let layouter = &mut env.layouter;
        let thoth = &env.thoth;
        let flags = deps_flags(layouter, thoth);
        let about = make_about(layouter, thoth);
        Deps { flags, about }
    }
}

fn make_about(layouter: &mut TextLayouter, thoth: &Thoth) -> String {
    layouter.clear();
    layouter
        .line("Reads the 'Cargo.toml' associated with each tracked project.")
        .line("Consider using the '--project' flag to limit the scope of the dependency resolution.")
        .blank_line()
        .line("Argos sorts declared dependencies into two buckets:")
        .list(|list| {
            list.list_member("Git repositories")
                .list_member("Crates.io");
        })
        .blank_line()
        .header("Git repositories")
        .line("Every dependency defined in 'Cargo.toml' using 'dep_name = { git = \"GITURL\" }'.")
        .blank_line()
        .header("Crates.io")
        .line("Every dependency defined in 'Cargo.toml' using 'dep_name = \"SEMVER\"'.")
        .blank_line()
        .line("The parsing of Cargo.toml is quite naive, and probably unsuitable for any project using more than the simple '[dependencies]' table.")
        .blank_line()
        .line("While the tracking status of all dependencies is reported, keep in mind that Argos can only track git repositories.")
        .render(thoth)
        .expect("invalid utf")
}

impl<'c> CliCommand<'c> for Deps {
    fn name(&self) -> String {
        "deps".to_string()
    }
    fn short_about(&self) -> String {
        "Prints the resolved Kahn execution order and dependency edges across all tracked repos."
            .to_string()
    }
    fn long_about(&self) -> String {
        self.about.clone()
    }
    fn flags(&self) -> &Vec<CliFlag> {
        &self.flags
    }
    fn subcommands(&self) -> Vec<std::rc::Rc<dyn CliCommand<'c>>> {
        vec![]
    }
    fn execute(&self, _cli: &eshu::Cli<'c>) {}
}
