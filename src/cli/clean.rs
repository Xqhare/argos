use std::io::stdin;

use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag, MAX_HELP_TEXT_WIDTH};
use nabu::Array;

use crate::{
    cli::{flags::clean_flags, get_repo_list_or_projects},
    env::{Environment, RepoEnvironment},
    error::ArgosResult,
};
pub fn cli_clean<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    let projects = get_repo_list_or_projects(cli, env);
    let clean_repos = cli.is_flag_entered("repos");
    let clean_shared_cache = cli.is_flag_entered("shared-cache");
    let clean_docker_images = cli.is_flag_entered("docker-images");
    let clean_history = cli.is_flag_entered("history");
    let clean_tracking = cli.is_flag_entered("tracking");
    let purge = cli.is_flag_entered("purge");
    let purge_all = cli.is_flag_entered("purge-all");
    let dry_run = cli.is_flag_entered("dry-run");
    let yes_overwrite = cli.is_flag_entered("yes");
    if !clean_repos
        && !clean_shared_cache
        && !clean_docker_images
        && !clean_history
        && !clean_tracking
        && !purge
        && !purge_all
    {
        println!();
        println!(
            "The clean subcommand requires the use of at least one flag to specify what data to delete."
        );
        println!();
        cli.print_help();
        return;
    }
    let (mut dry, do_dry) = {
        if dry_run {
            (Vec::<String>::with_capacity(128), true)
        } else {
            (Vec::with_capacity(0), false)
        }
    };
    if !dry_run && !yes_overwrite {
        if !get_user_confirmation() {
            return;
        }
    }
    println!("get deleted fucko!");
    if do_dry {
        let mut dry_run_layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH - 1);
        dry_run_layouter.reserve(dry.len() + 5);
        dry_run_layouter
            .line("Argos is doing a 'dry-run'. No changes will be made.")
            .blank_line()
            .line("Actions Argos *would* have taken are prepended with a '>'.")
            .line("E.g. '> Argos would now clean …'.")
            .blank_line();
        for entry in dry {
            dry_run_layouter.line(entry);
        }
        let text = dry_run_layouter.render(&env.thoth).expect("Invalid utf");
        println!("{text}");
        return;
    }
}

fn gather_project_files(repos: &Array, env: &Environment) -> ArgosResult<Vec<RepoEnvironment>> {
    let mut out = Vec::with_capacity(repos.len());
    for repo in repos {
        out.push(RepoEnvironment::new(&repo.to_string(), env)?)
    }
    Ok(out)
}

fn get_user_confirmation() -> bool {
    let mut s = String::new();
    println!(
        "You are about to delete files permanently. There is no built-in way of recovering these files. Are you sure? Type 'Yes. Delete my files!' to confirm. "
    );
    stdin()
        .read_line(&mut s)
        .expect("Did not enter a valid string");
    let s = s.trim();
    if s == "Yes. Delete my files!" {
        true
    } else {
        println!("Aborting.");
        println!("'{s}' does not match 'Yes. Delete my files!'.");
        println!("No files were deleted.");
        false
    }
}

pub struct Clean {
    about: String,
    flags: Vec<CliFlag>,
}
impl Clean {
    pub fn new(env: &mut Environment) -> Clean {
        let about = {
            env.layouter.clear();
            env.layouter
                .line("Used to free up disk space.")
                .blank_line()
                .line("Argos limits the space that it uses by itself.")
                .line("Calling this during normal usage is not necessary.")
                .blank_line()
                .line("This is most useful when dealing with flaky repos or if you need to clean up failed runs manually.")
                .blank_line()
                .line("Please note this will delete data without any in-built way of recovering that data.")
                .render(&env.thoth)
                .expect("Invalid utf")
        };
        Clean {
            about,
            flags: clean_flags(&mut env.layouter, &env.thoth),
        }
    }
}
impl<'c> CliCommand<'c> for Clean {
    fn name(&self) -> String {
        "clean".to_string()
    }
    fn short_about(&self) -> String {
        "Remove data from disk.".to_string()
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
