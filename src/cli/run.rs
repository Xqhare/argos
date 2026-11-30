use std::process::exit;

use athena::{
    process::{IoNiceClass, SchedulerPolicy, set_ionice_value, set_scheduler},
    text_layouter::TextLayouter,
};
use eshu::{CliCommand, CliFlag, MAX_HELP_TEXT_WIDTH, Store};
use thoth::Thoth;

use crate::{
    cli::flags::{globals::get_projects, run_flags},
    continuously_integrate,
    env::Environment,
    error::{
        ArgosError, ArgosResult,
        exit_codes::{EXIT_ERR, EXIT_LOCKED, EXIT_OK, EXIT_USAGE},
    },
    make_repo_list,
};

pub fn cli_run<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    if env.lockfile.exists() {
        eprintln!(
            "Lockfile found. Another Argos instance may be running or Argos crashed in a previous run.\n\nRemove '{:#?}' if error persists and you have made sure no other Argos instance is active.",
            env.lockfile
        );
        exit(EXIT_LOCKED)
    } else {
        if let Err(err) = std::fs::write(&env.lockfile, &[]) {
            eprintln!("Cannot write lockfile. Aborting.\n\nError: {err}");
            exit(EXIT_ERR)
        }
    }
    let projects = {
        let supplied = get_projects(cli, env);
        if supplied.is_empty() {
            match make_repo_list(env) {
                Ok(list) => list,
                Err(err) => {
                    eprintln!("Cannot create repo list.\n\nError: '{err}'");
                    exit(EXIT_ERR)
                }
            }
        } else {
            supplied
        }
    };
    if cli.is_flag_entered("idle") {
        if let Err(err) = setup_process() {
            eprintln!("Cannot setup process with 'IDLE' scheduler.\n\nError: '{err}'");
            exit(EXIT_ERR)
        }
    }
    let skip_unchanged = cli.is_flag_entered("skip-unchanged");
    let mut dry_run_layouter = {
        let mut layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH - 1);
        layouter.reserve(128);
        layouter
            .line("Argos is doing a 'dry-run'. No changes will be made.")
            .blank_line()
            .line("Actions Argos *would* have taken are prepended with a '>'.")
            .line("E.g. '> Argos would now clone the repo …'.")
            .blank_line();
        layouter
    };
    let dry_run: Option<()> = if cli.is_flag_entered("dry-run") {
        Some(())
    } else {
        None
    };
    let (mut dry, do_dry) = {
        if dry_run.is_some() {
            (Vec::<String>::with_capacity(64), true)
        } else {
            (Vec::with_capacity(0), false)
        }
    };
    let no_commit = cli.is_flag_entered("no-commit");
    let steps = get_steps(cli, env);
    if let Err(err) = continuously_integrate(
        env,
        projects,
        skip_unchanged,
        no_commit,
        &steps,
        do_dry,
        &mut dry,
    ) {
        eprintln!("Error during integration.\n\nError: '{err}'");
        exit(EXIT_ERR)
    }
    if let Err(err) = std::fs::remove_file(&env.lockfile) {
        eprintln!(
            "Cannot remove lockfile. Please remove '{:#?}' manually.\n\nError: {err}",
            env.lockfile
        );
        exit(EXIT_ERR)
    }
    if do_dry {
        for entry in dry {
            dry_run_layouter.line(entry);
        }
        let text = dry_run_layouter.render(&env.thoth).expect("Invalid utf");
        println!("{text}");
        exit(EXIT_OK)
    }
}

fn setup_process() -> ArgosResult<()> {
    if let Err(e) = set_scheduler(SchedulerPolicy::Idle, 19) {
        return Err(ArgosError::SetupProcess(format!(
            "Failed to set scheduler: {e}"
        )));
    }
    if let Err(e) = set_ionice_value(IoNiceClass::Idle, 0) {
        return Err(ArgosError::SetupProcess(format!(
            "Failed to set ionice value: {e}"
        )));
    }
    Ok(())
}
fn get_steps<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) -> Option<Vec<String>> {
    let mut tmp: Vec<String> = Vec::with_capacity(9);
    if cli.is_flag_entered("steps") {
        let stored = cli
            .get_flag_store("steps")
            .expect("Eshu ensures a required Store to have a store");
        match stored {
            Store::Value(ary) => {
                let valid_steps: [&str; 10] = [
                    "all",
                    "build",
                    "test",
                    "examples-test",
                    "doc",
                    "doc-test",
                    "clippy",
                    "format",
                    "update",
                    "license",
                ];
                for entry in ary {
                    if valid_steps.contains(&entry.as_str()) {
                        if entry == "all" {
                            tmp.clear();
                            tmp.extend(
                                valid_steps[1..]
                                    .iter()
                                    .map(|e| e.to_string())
                                    .collect::<Vec<String>>(),
                            );
                            break;
                        } else {
                            tmp.push(entry.clone());
                        }
                    } else {
                        env.layouter.clear();
                        let steps_flag = cli.get_flag("steps").expect("Must exist");
                        let err = env
                            .layouter
                            .line(format!("'{entry}' is not a valid step."))
                            .blank_line()
                            .line("Available steps:")
                            .indented(|ind| {
                                ind.list(|list| {
                                    list.list_member("all")
                                        .list_member("build")
                                        .list_member("test")
                                        .list_member("examples-test")
                                        .list_member("doc")
                                        .list_member("doc-test")
                                        .list_member("clippy")
                                        .list_member("format")
                                        .list_member("update")
                                        .list_member("license");
                                });
                            })
                            .line(steps_flag.make_help())
                            .render(&env.thoth)
                            .expect("Must be valid utf");
                        eprintln!("{err}");
                        exit(EXIT_USAGE)
                    }
                }
            }
            _ => {
                unreachable!(
                    "Eshu ensures that the return cannot be `KeyValue` (`StoreType::Value`) or `Exists` (store is required)"
                )
            }
        }
    }
    if tmp.is_empty() { None } else { Some(tmp) }
}

pub struct Run {
    flags: Vec<CliFlag>,
    about: String,
}

impl Run {
    pub fn new(env: &mut Environment) -> Run {
        let layouter = &mut env.layouter;
        let thoth = &env.thoth;
        let flags = run_flags(layouter, thoth);
        layouter.clear();
        let about = make_about(layouter, thoth);
        layouter.clear();
        Run { flags, about }
    }
}

fn make_about(layouter: &mut TextLayouter, thoth: &Thoth) -> String {
    layouter
        .line("This command is the only way to start any run of the CI pipeline.")
        .line("It is used for manual and automatic execution.")
        .blank_line()
        .line("Manual execution")
        .blank_line()
        .line("Use 'argos run' for a full execution of all configured steps on all projects.")
        .line("Consider the use of '--skip-unchanged' to skip projects that have not change since their last run, or '--dry-run' to see what would happen and why.")
        .blank_line()
        .line("Automatic execution")
        .blank_line()
        .line("Invoke 'argos run --idle --skip-unchanged' when running the CI pipeline automatically.")
    .render(thoth).unwrap()
}

impl<'c> CliCommand<'c> for Run {
    fn name(&self) -> String {
        "run".to_string()
    }
    fn short_about(&self) -> String {
        "Runs the argos CI pipeline for all tracked projects.".to_string()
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
