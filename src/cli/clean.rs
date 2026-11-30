use eshu::{CliCommand, CliFlag};

use crate::env::Environment;

pub struct Clean {
    about: String,
    flags: Vec<CliFlag>,
}
impl Clean {
    pub fn new(env: &mut Environment) -> Clean {
        Clean {
            about: "Clean".to_string(),
            flags: vec![],
        }
    }
}
impl<'c> CliCommand<'c> for Clean {
    fn name(&self) -> String {
        "clean".to_string()
    }
    fn short_about(&self) -> String {
        "Cleans.".to_string()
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
    fn execute(&self, cli: &eshu::Cli<'c>) {}
}
