use std::rc::Rc;

use eshu::{Cli, CliBuilder};
use horae::Utc;

use crate::{
    cli::{
        clean::Clean,
        flags::globals::global_flags,
        run::{Run, cli_run},
    },
    env::Environment,
    error::ArgosResult,
};

mod clean;
mod flags;
// mod config;
// mod deps;
// mod logs;
mod run;
// mod status;

pub fn cli(env: &mut Environment) -> Result<(), Box<dyn std::error::Error>> {
    let cli = make_cli(env)?.parse();
    if cli.is_subcommand_entered("run") {
        cli_run(&cli, env);
    }
    if cli.is_subcommand_entered("clean") {}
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
    Ok(Cli::new("argos")
        .with_author_and_publish_date(
            env!("CARGO_PKG_AUTHORS").to_string(),
            Utc::now().to_rfc3339(), // Technically 'compile date'
        )
        .with_version(env!("CARGO_PKG_VERSION"))
        .with_about(&about)
        .with_global_flags(global_flags(layouter, thoth))
        .without_auto_execution()
        .add_command(Rc::new(Run::new(env)))
        .add_command(Rc::new(Clean::new(env))))
}

#[test]
fn validate_cli() {
    let cli = make_cli(&mut Environment::new().unwrap());
    assert!(cli.is_ok());
    let cli = cli.unwrap();
    cli.parse_custom(vec!["/invalid_testing_path/argos".to_string()]);
}
