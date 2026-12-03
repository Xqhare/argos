use athena::text_layouter::TextLayouter;
use eshu::{CliCommand, CliFlag};
use thoth::Thoth;

use crate::{
    cli::{eprint_and_exit, flags::logs_flags},
    env::Environment,
    error::{ArgosError, ArgosResult},
};

pub fn cli_logs<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    let entry_amount = {
        if let Some(store) = cli.get_flag_store("line-number")
            && let Some(ary) = store.as_value()
            && !ary.is_empty()
        {
            match ary[0].parse::<usize>() {
                Ok(res) => res,
                Err(err) => {
                    eprint_and_exit(
                        format!(
                            "Cannot parse '{}' into a positive integer.\nError: '{err:#?}'",
                            ary[0]
                        ),
                        env,
                    );
                    unreachable!("above fn exits")
                }
            }
        } else {
            10
        }
    };
    match exec(entry_amount) {
        Ok(out) => println!("{out}"),
        Err(err) => {
            eprint_and_exit(format!("Cannot execute.\nError: '{err:#?}'"), env);
            unreachable!("above fn exits")
        }
    };
}

fn exec(entry_amount: usize) -> ArgosResult<String> {
    let proc = std::process::Command::new("journalctl")
        .arg("-n")
        .arg(format!("{entry_amount}"))
        .arg("-u")
        .arg("argos.service")
        .output()
        .map_err(|e| ArgosError::SetupProcess(format!("Failed to execute: {e}")))?;

    if !proc.status.success() {
        return Err(ArgosError::SetupProcess(format!(
            "Failed to execute: {:#?}",
            proc.stderr
        )));
    } else {
        Ok(String::from_utf8_lossy(&proc.stdout).to_string())
    }
}

pub struct Logs {
    flags: Vec<CliFlag>,
    about: String,
}

impl Logs {
    pub fn new(env: &mut Environment) -> Logs {
        let layouter = &mut env.layouter;
        let thoth = &env.thoth;
        let flags = logs_flags(layouter, thoth);
        layouter.clear();
        let about = make_about(layouter, thoth);
        layouter.clear();
        Logs { flags, about }
    }
}

fn make_about(layouter: &mut TextLayouter, thoth: &Thoth) -> String {
    layouter.clear();
    layouter
        .line("So you don't have to remember the systemd flags when checking why a scheduled run failed.")
        .blank_line()
        .line("By default shows the last 10 journal entries. Use --line-number to change.")
        .render(thoth)
        .unwrap()
}

impl<'c> CliCommand<'c> for Logs {
    fn name(&self) -> String {
        "logs".to_string()
    }
    fn short_about(&self) -> String {
        "Thin wrapper around 'journalctl -u argos.service'.".to_string()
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
