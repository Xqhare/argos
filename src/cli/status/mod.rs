use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag};
use thoth::Thoth;

use crate::{
    cli::{
        flags::status_flags,
        status::utils::{
            collect_status_report, evaluate_health, parse_status_options, render::emit_report,
        },
    },
    env::Environment,
    error::ArgosResult,
};

mod tests;
mod utils;

/// Runs the `status` subcommand.
///
/// Returns `Ok(true)` for normal exit (`0`), or `Ok(false)` when `--check`
/// detects an unhealthy state (so the caller can clean up the lockfile and exit `1`).
pub fn cli_status(cli: &eshu::Cli<'_>, env: &mut Environment) -> ArgosResult<bool> {
    let opts = parse_status_options(cli, env)?;
    let report = collect_status_report(&opts, env)?;

    if opts.check {
        return Ok(evaluate_health(&report));
    }

    let history_mode = opts.history.is_some();
    emit_report(&opts, &report, history_mode, &mut env.layouter, &env.thoth)?;
    Ok(true)
}

// Eshu CliCommand Definition

pub struct Status {
    flags: Vec<CliFlag>,
    about: String,
}

impl Status {
    pub fn new(env: &mut Environment) -> Status {
        let layouter = &mut env.layouter;
        let thoth = &env.thoth;
        let flags = status_flags(layouter, thoth);
        layouter.clear();
        let about = make_about(layouter, thoth);
        layouter.clear();
        Status { flags, about }
    }
}

fn make_about(layouter: &mut TextLayouter, thoth: &Thoth) -> String {
    layouter.clear();
    layouter
        .line("Prints:")
        .list(|list| {
            list.list_member("Service: For the systemctl service status.");
            list.list_member("Git root: The configured git root.");
            list.list_member("Tracking: The total number of tracked projects.");
            list.list_member("Totals of: Passing, Failing, Skipped and never run projects");
            list.list_member(
                "List: Of all projects with more information about the specific project.",
            );
        })
        .render(thoth)
        .unwrap()
}

impl<'c> CliCommand<'c> for Status {
    fn name(&self) -> String {
        "status".to_string()
    }
    fn short_about(&self) -> String {
        "Print status information about Argos.".to_string()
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
