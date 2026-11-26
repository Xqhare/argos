use std::str::FromStr;

use eshu::{CliCommand, CliFlag};

use crate::error::ArgosResult;

pub fn run_subcmd<'a>() -> ArgosResult<Box<dyn CliCommand<'a>>> {
    todo!()
}

struct Run {
    vec: Vec<CliFlag>,
}

impl<'c> CliCommand<'c> for Run {
    fn name(&self) -> String {
        "run".to_string()
    }
    fn short_about(&self) -> String {
        "Runs the argos CI pipeline for all tracked projects.".to_string()
    }
    fn long_about(&self) -> String {
        "All CI runs are started with this sub-command.\n\n".to_string()
    }
    fn flags(&self) -> &Vec<CliFlag> {
        &self.vec
    }
    fn subcommands(&self) -> Vec<std::rc::Rc<dyn CliCommand<'c>>> {
        vec![]
    }
    fn execute(&self, cli: &eshu::Cli<'c>) {}
}
