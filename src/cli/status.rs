use athena::{XffString, text_layouter::TextLayouter};
use eshu::{CliCommand, CliFlag};
use mawu::XffValue;
use nabu::{Number, Object, xff};
use thoth::Thoth;

use crate::{
    cli::{flags::status_flags, get_repo_list_or_projects},
    env::Environment,
    error::{ArgosError, ArgosResult},
};

pub fn cli_status<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) -> ArgosResult<()> {
    let projects = get_repo_list_or_projects(cli, env);
    let format = get_format(cli)?;
    Ok(())
}

/// Server: [ServerStatus]
///     Last run [OK | FAIL] @ YYYY-MM-DDTHH:MM:SSZ; Ended @ …
///     Next run @ …
///     Memory usage: NUM
///     Cpu usage in sec: NUM
///     Load state: STATE
///     Active state: STATE
///     Sub state: STATE
///
/// Git Root: [URI]
/// Tracking: 42 repositories
///
/// Passing: 20 | Failing: 15 | Skipped: 5 | Never run: 2
fn generate_general_status(env: &mut Environment) -> ArgosResult<String> {
    let layouter = &mut env.layouter;
    layouter.clear();

    Ok(layouter.render(&env.thoth).expect("invalid utf"))
}

fn generate_sevice_status(layouter: &mut TextLayouter) -> ArgosResult<String> {
    layouter.clear()
}

fn exec_and_parse() -> ArgosResult<Object> {
    let mut obj = Object::new();
    obj.insert("next_run", exec_systemctl_next_run()?);
    for line in exec_show_systemctl()?.lines() {
        if let Some((before, after)) = line.split_once('=') {
            let before = before.trim().to_lowercase();
            let after = after.trim();
            match before.as_str() {
                "result" => obj.insert("result", XffValue::String(XffString::from(after))),
                "execmainstarttimestamp" => {
                    obj.insert("start", XffValue::String(XffString::from(after)))
                }
                "execmainexittimestamp" => {
                    obj.insert("exit", XffValue::String(XffString::from(after)))
                }
                "memorypeak" => obj.insert(
                    "mem",
                    XffValue::Number(Number::from(after.parse::<usize>().map_err(|err| {
                        ArgosError::Cli(format!(
                            "Cannot parse '{after}' to a number.\nError: '{err:#?}'"
                        ))
                    })?)),
                ),
                "cpuusagensec" => obj.insert(
                    "cpu",
                    XffValue::Number(Number::from(after.parse::<usize>().map_err(|err| {
                        ArgosError::Cli(format!(
                            "Cannot parse '{after}' to a number.\nError: '{err:#?}'"
                        ))
                    })?)),
                ),
                "loadstate" => obj.insert("load", XffValue::String(XffString::from(after))),
                "activestate" => {
                    if after.to_lowercase() == "failed" {
                        obj.insert("active_logs", xff!(exec_query_journalctl_failed_service()?));
                    }
                    obj.insert("active", XffValue::String(XffString::from(after)));
                }
                "substate" => obj.insert("sub", XffValue::String(XffString::from(after))),
                _ => {
                    debug_assert!(false, "Shouldn't be hit? Unknown key: '{before}'")
                }
            }
        }
    }
    Ok(obj)
}
fn exec_query_journalctl_failed_service() -> ArgosResult<String> {
    let proc = std::process::Command::new("journalctl")
        .arg("-u")
        .arg("argos.service")
        .arg("-n")
        .arg("5")
        .arg("-no-pager")
        .arg("-o")
        .arg("cat")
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
fn exec_systemctl_next_run() -> ArgosResult<String> {
    let proc = std::process::Command::new("systemctl")
        .arg("show")
        .arg("argos.timer")
        .arg("-p")
        .arg("NextElapseUSecRealtime")
        .output()
        .map_err(|e| ArgosError::SetupProcess(format!("Failed to execute: {e}")))?;

    if !proc.status.success() {
        return Err(ArgosError::SetupProcess(format!(
            "Failed to execute: {:#?}",
            proc.stderr
        )));
    } else {
        let tmp = String::from_utf8_lossy(&proc.stdout).to_string();
        if let Some((_, date)) = tmp.split_once('=') {
            Ok(date.trim().to_string())
        } else {
            Err(ArgosError::Cli(format!(
                "Unknown return format, does not contain '=': '{tmp}'"
            )))
        }
    }
}
fn exec_show_systemctl() -> ArgosResult<String> {
    let proc = std::process::Command::new("systemctl")
        .arg("show")
        .arg("argos.service")
        .arg("--no-pager")
        .arg("-p")
        .arg("LoadState")
        .arg("-p")
        .arg("ActiveState")
        .arg("-p")
        .arg("SubState")
        .arg("-p")
        .arg("Result")
        .arg("-p")
        .arg("ExecMainStartTimestamp")
        .arg("-p")
        .arg("ExecMainExitTimestamp")
        .arg("-p")
        .arg("MemoryPeak")
        .arg("-p")
        .arg("CPUUsageNSec")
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

enum Format {
    Txt,
    Md,
    Toml,
    Json,
    Csv,
    Xff,
}

fn get_format<'c>(cli: &eshu::Cli<'c>) -> ArgosResult<Format> {
    if let Some(store) = cli.get_flag_store("format") {
        if let Some(value) = store.as_value()
            && !value.is_empty()
        {
            match value[0].to_lowercase().as_str() {
                "txt" => Ok(Format::Txt),
                "md" => Ok(Format::Md),
                "toml" => Ok(Format::Toml),
                "json" => Ok(Format::Json),
                "csv" => Ok(Format::Csv),
                "xff" => Ok(Format::Xff),
                _ => Err(ArgosError::Cli(format!(
                    "Passed value '{}' not a supported format.",
                    value[0]
                ))),
            }
        } else {
            unreachable!("Eshu handles req. flag stores")
        }
    } else {
        Ok(Format::Md)
    }
}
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
