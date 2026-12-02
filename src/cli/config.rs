use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag};
use mawu::{MawuContents, XffValue};
use nabu::xff;
use thoth::Thoth;

use crate::{
    cli::{eprint_and_exit, flags::config_flags},
    env::Environment,
};

pub fn cli_config<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    if cli.is_flag_entered("track") {
        let names = cli.get_flag_store("track").expect("required Store");
        let mut list = match mawu::read::json(&env.repo_list_path) {
            Ok(list) => list,
            Err(err) => {
                eprint_and_exit(
                    format!("Cannot gather needed project files.\nError: '{err:#?}'"),
                    env,
                );
                unreachable!("Previous fn exits")
            }
        };
        if let Some(obj) = list.as_object_mut()
            && let Some(repos) = obj.get_mut("repos")
            && let Some(repos) = repos.as_array_mut()
            && let Some(names) = names.as_value()
        {
            for name in names {
                let name = xff!(name);
                if !repos.contains(&name) {
                    repos.push(name);
                } else {
                    println!("{name} already tracked. Skipping & continuing.")
                }
            }
        }
        if let Err(err) = mawu::write(&env.repo_list_path, MawuContents::Json(list)) {
            eprint_and_exit(
                format!("Cannot write new tracking file.\nError: '{err:#?}'"),
                env,
            );
        }
    } else if cli.is_flag_entered("untrack") {
        let names = cli.get_flag_store("untrack").expect("required Store");
        let mut list = match mawu::read::json(&env.repo_list_path) {
            Ok(list) => list,
            Err(err) => {
                eprint_and_exit(
                    format!("Cannot gather needed project files.\nError: '{err:#?}'"),
                    env,
                );
                unreachable!("Previous fn exits")
            }
        };
        if let Some(obj) = list.as_object_mut()
            && let Some(repos) = obj.get_mut("repos")
            && let Some(repos) = repos.as_array_mut()
            && let Some(names) = names.as_value()
        {
            for name in names {
                let xff_name = xff!(name);
                if let Some(idx) = repos.iter().position(|repo| repo == &xff_name) {
                    repos.remove(idx);
                } else {
                    println!("{name} not tracked; Cannot untrack. Skipping & continuing.")
                }
            }
        }
        if let Err(err) = mawu::write(&env.repo_list_path, MawuContents::Json(list)) {
            eprint_and_exit(
                format!("Cannot write new tracking file.\nError: '{err:#?}'"),
                env,
            );
        }
    } else if cli.is_flag_entered("git-root") {
        let names = cli.get_flag_store("git-root").expect("required Store");
        let mut list = match mawu::read::json(&env.repo_list_path) {
            Ok(list) => list,
            Err(err) => {
                eprint_and_exit(
                    format!("Cannot gather needed project files.\nError: '{err:#?}'"),
                    env,
                );
                unreachable!("Previous fn exits")
            }
        };
        if let Some(obj) = list.as_object_mut()
            && let Some(repos) = obj.get_mut("git_root")
            && let Some(names) = names.as_value()
        {
            if names.len() > 1 || names.is_empty() {
                eprint_and_exit(
                    format!("Got several git-roots. You may only supply one.\n\nGot: '{names:#?}'"),
                    env,
                );
            }
            *repos = xff!(names[0].clone());
        }
        if let Err(err) = mawu::write(&env.repo_list_path, MawuContents::Json(list)) {
            eprint_and_exit(
                format!("Cannot write new tracking file.\nError: '{err:#?}'"),
                env,
            );
        }
    } else {
        cli.print_help();
    }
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
