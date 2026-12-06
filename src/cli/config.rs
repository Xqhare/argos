use std::fs::rename;

use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag};
use mawu::{MawuContents, XffValue};
use nabu::xff;
use thoth::Thoth;

use crate::{
    cli::flags::config_flags,
    env::Environment,
    error::{ArgosError, ArgosResult},
    utils::validate_git_root,
};

pub fn cli_config<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) -> ArgosResult<()> {
    let mut list = mawu::read::json(&env.repo_list_path)?;

    if cli.is_flag_entered("track") || cli.is_flag_entered("untrack") {
        if let Some(obj) = list.as_object_mut()
            && let Some(repos) = obj.get_mut("repos")
            && let Some(repos) = repos.as_array_mut()
        {
            if let Some(to_track) = cli.get_flag_store("track") {
                for name in to_track
                    .as_value()
                    .expect("Value is required and must exist")
                {
                    let name = xff!(name);
                    if !repos.contains(&name) {
                        repos.push(name);
                    } else {
                        println!("{name} already tracked. Skipping & continuing.")
                    }
                }
            }
            if let Some(to_untrack) = cli.get_flag_store("untrack") {
                for name in to_untrack.as_value().expect("Value must exist") {
                    let name = xff!(name);
                    if repos.contains(&name) {
                        if let Some(idx) = repos.iter().position(|repo| repo == &name) {
                            repos.remove(idx);
                        } else {
                            unreachable!(
                                "repos contains name, so it really shoud find an index to remove"
                            )
                        }
                    } else {
                        println!("{name} not tracked; Cannot untrack. Skipping & continuing.")
                    }
                }
            }
        }
        let tmp_path = env.argos_root_path.join(".tmp_file.json");
        mawu::write(&tmp_path, MawuContents::Json(list.clone()))?;
        rename(tmp_path, &env.repo_list_path)
            .map_err(|err| ArgosError::Cli(format!("Cannot update!\nError: ’{err:#?}'")))?;
    }
    if cli.is_flag_entered("git-root") {
        let names = cli.get_flag_store("git-root").expect("required Store");
        if let Some(obj) = list.as_object_mut()
            && let Some(root) = obj.get_mut("git_root")
            && let Some(names) = names.as_value()
        {
            if names.len() > 1 || names.is_empty() {
                return Err(ArgosError::Cli(format!(
                    "Got several git-roots. You may only supply one.\n\nGot: '{names:#?}'"
                )));
            }
            let pos_root = names[0].clone();
            if validate_git_root(&pos_root) {
                let normalised_root = if pos_root.ends_with('/') {
                    pos_root
                } else {
                    format!("{}/", pos_root)
                };
                *root = xff!(normalised_root);
            } else {
                return Err(ArgosError::Cli(format!(
                    "Invalid git root!\nGot: '{pos_root}'."
                )));
            }
            let tmp_path = env.argos_root_path.join(".tmp_file.json");
            mawu::write(&tmp_path, MawuContents::Json(list.clone()))?;
            rename(tmp_path, &env.repo_list_path)
                .map_err(|err| ArgosError::Cli(format!("Cannot update!\nError: ’{err:#?}'")))?;
        } else {
            return Err(ArgosError::Cli(format!(
                "Invalid input for 'argos config --git-root':\nGot: '{names:#?}\nWith list: '{list:#?}''"
            )));
        }
    }
    if !cli.is_flag_entered("track")
        && !cli.is_flag_entered("untrack")
        && !cli.is_flag_entered("git-root")
    {
        cli.print_help();
    }
    Ok(())
}
pub struct Config {
    flags: Vec<CliFlag>,
    about: String,
}

impl Config {
    pub fn new(env: &mut Environment) -> Config {
        let layouter = &mut env.layouter;
        let thoth = &env.thoth;
        let flags = config_flags();
        layouter.clear();
        let about = make_about(layouter, thoth);
        layouter.clear();
        Config { flags, about }
    }
}

fn make_about(layouter: &mut TextLayouter, thoth: &Thoth) -> String {
    layouter.clear();
    layouter
        .line("This command is updates the 'repo_tracking.json' file, so you don't have to.")
        .render(thoth)
        .unwrap()
}

impl<'c> CliCommand<'c> for Config {
    fn name(&self) -> String {
        "config".to_string()
    }
    fn short_about(&self) -> String {
        "Add or remove projects from being tracked by argos or update the git root.".to_string()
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
