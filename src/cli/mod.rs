use std::{process::exit, rc::Rc};

use eshu::{Cli, CliBuilder};
use horae::Utc;
use nabu::Array;

use crate::{
    cli::{
        clean::{Clean, cli_clean},
        config::{Config, cli_config},
        deps::{Deps, cli_deps},
        flags::globals::{get_projects, global_flags},
        logs::{Logs, cli_logs},
        run::{Run, cli_run},
        status::{Status, cli_status},
    },
    env::Environment,
    error::{ArgosResult, exit_codes::EXIT_ERR},
    make_repo_list, remove_lockfile,
    utils::sort_repo_list,
    write_lockfile,
};

mod clean;
mod config;
mod deps;
mod flags;
mod logs;
mod run;
mod status;

pub fn cli(env: &mut Environment) -> Result<(), Box<dyn std::error::Error>> {
    let cli = make_cli(env)?.parse();
    write_lockfile(&env.lockfile);
    if let Some(inner_cli) = cli.get_subcommand_cli("run") {
        if let Err(err) = cli_run(&inner_cli, env) {
            eprint_and_exit(format!("{err:#?}"), env);
        }
    } else if let Some(inner_cli) = cli.get_subcommand_cli("clean") {
        if let Err(err) = cli_clean(&inner_cli, env) {
            eprint_and_exit(format!("{err:#?}"), env);
        }
    } else if let Some(inner_cli) = cli.get_subcommand_cli("config") {
        if let Err(err) = cli_config(&inner_cli, env) {
            eprint_and_exit(format!("{err:#?}"), env);
        }
    } else if let Some(inner_cli) = cli.get_subcommand_cli("deps") {
        if let Err(err) = cli_deps(&inner_cli, env) {
            eprint_and_exit(format!("{err:#?}"), env);
        }
    } else if let Some(inner_cli) = cli.get_subcommand_cli("logs") {
        if let Err(err) = cli_logs(&inner_cli) {
            eprint_and_exit(format!("{err:#?}"), env);
        }
    } else if let Some(inner_cli) = cli.get_subcommand_cli("status") {
        match cli_status(&inner_cli, env) {
            Ok(true) => {}
            Ok(false) => {
                let _ = remove_lockfile(&env.lockfile);
                exit(EXIT_ERR)
            }
            Err(err) => eprint_and_exit(format!("{err:#?}"), env),
        }
    } else {
        cli.print_help();
    }
    if !remove_lockfile(&env.lockfile) {
        exit(EXIT_ERR)
    }
    Ok(())
}
fn make_cli<'cli>(env: &mut Environment) -> ArgosResult<CliBuilder<'cli>> {
    let layouter = &mut env.layouter;
    let thoth = &env.thoth;
    let about = layouter
        .line("A custom home-lab CI pipeline.")
        .blank_line()
        .line("For rust projects only.")
        .blank_line()
        .line("Please refer to https://github.com/xqhare/argos if unfamiliar with the software.")
        .render(&thoth)
        .expect("Invalid text");
    layouter.clear();
    Ok(Cli::new("Argos")
        .with_author_and_publish_date(
            env!("CARGO_PKG_AUTHORS").to_string(),
            Utc::now().to_rfc3339(), // Technically 'compile date'
        )
        .with_version(env!("CARGO_PKG_VERSION"))
        .with_about(&about)
        .with_global_flags(global_flags(layouter, thoth))
        .without_auto_execution()
        .add_command(Rc::new(Run::new(env)))
        .add_command(Rc::new(Config::new(env)))
        .add_command(Rc::new(Clean::new(env)))
        .add_command(Rc::new(Deps::new(env)))
        .add_command(Rc::new(Logs::new(env)))
        .add_command(Rc::new(Status::new(env))))
}

fn eprint_and_exit(msg: String, env: &Environment) {
    eprintln!("{msg}");
    let _ = remove_lockfile(&env.lockfile);
    exit(EXIT_ERR)
}
/// Returns the projects passed in via the '--project' flag.
///
/// If the flag is not used, returns the projects from the 'repo_list'
///
/// Also sorts the projects with kahns
fn get_repo_list_or_projects<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) -> Array {
    let supplied = get_projects(cli, env);
    let unsorted = if supplied.is_empty() {
        match make_repo_list(env) {
            Ok(list) => list,
            Err(err) => {
                eprint_and_exit(format!("Cannot create repo list.\n\nError: '{err}'"), env);
                unreachable!("above fn exits")
            }
        }
    } else {
        supplied
    };
    match sort_repo_list(&unsorted, env) {
        Ok(list) => list,
        Err(err) => {
            eprint_and_exit(format!("Cannot create repo list.\n\nError: '{err}'"), env);
            unreachable!("above fn exits")
        }
    }
}

#[test]
fn validate_cli() {
    let cli = make_cli(&mut Environment::new().unwrap());
    assert!(cli.is_ok());
    let cli = cli.unwrap();
    cli.parse_custom(vec!["/invalid_testing_path/argos".to_string()]);
}
