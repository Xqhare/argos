use std::{
    collections::HashSet,
    fs::{FileType, read_dir},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use athena::{
    XffString,
    text_layouter::{
        TextLayouter,
        bullet_chars::unicode::{BULLET, TRIANGULAR_BULLET, WHITE_BULLET},
    },
};
use eshu::{CliCommand, CliFlag};
use horae::Utc;
use mawu::XffValue;
use nabu::{Array, Number, Object, xff};
use thoth::Thoth;

use crate::{
    cli::{flags::status_flags, get_repo_list_or_projects},
    env::Environment,
    error::{ArgosError, ArgosResult},
    utils::cast_size_in_bytes_up,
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
/// Passing: 20 | Failing: 15 | Never run: 2 | Not run in last 30 days (Config issue?!): 5
fn generate_general_status(env: &mut Environment, format: &Format) -> ArgosResult<String> {
    let layouter = &mut env.layouter;
    let thoth = &env.thoth;
    layouter.clear();
    let (service, all_tracked_repos) = generate_sevice_status(layouter, thoth, format, env)?;
    let enumerated = generate_enumerated_status(layouter, thoth, env, &all_tracked_repos)?;
}

/// Returns (String, Array)
///
/// String == output
/// Array == repo_tracking.repos array
fn generate_sevice_status(
    layouter: &mut TextLayouter,
    thoth: &Thoth,
    format: &Format,
    env: &mut Environment,
) -> ArgosResult<(String, Array)> {
    layouter.clear();
    let main_bullet = if format == &Format::Txt || format == &Format::Md {
        '-'
    } else {
        BULLET
    };
    let sub_bullet = if format == &Format::Txt || format == &Format::Md {
        '*'
    } else {
        TRIANGULAR_BULLET
    };
    let sub_sub_bullet = if format == &Format::Txt || format == &Format::Md {
        '+'
    } else {
        WHITE_BULLET
    };
    let data = exec_and_parse()?;

    layouter.headed("Service:", |body| {
        body.indented(|ind| {
            ind.list(|list| {
                list.set_symbol(main_bullet);
                if let Some(res) = data.get("result")
                    && let Some(res) = res.as_string()
                {
                    list.list_member(format!("Last run: {res}"));
                    list.sublist(|sub| {
                        sub.set_symbol(sub_bullet);
                        if let Some(fail_reason) = data.get("result_reason")
                            && let Some(fail_reason) = fail_reason.as_string()
                        {
                            sub.list_member(format!("Failure reason: {fail_reason}"));
                        }
                        if let Some(start) = data.get("start")
                            && let Some(start) = start.as_string()
                            && let Some(exit) = data.get("exit")
                            && let Some(exit) = exit.as_string()
                            && let Some(mem) = data.get("mem")
                            && let Some(mem) = mem.as_number()
                            && let Some(mem) = mem.into_usize()
                            && let Some(cpu) = data.get("cpu")
                            && let Some(cpu) = cpu.as_number()
                            && let Some(cpu) = cpu.into_usize()
                            && let Some(loadstate) = data.get("load")
                            && let Some(loadstate) = loadstate.as_string()
                            && let Some(activestate) = data.get("active")
                            && let Some(activestate) = activestate.as_string()
                            && let Some(substate) = data.get("sub")
                            && let Some(substate) = substate.as_string()
                        {
                            if let Some(logs) = data.get("active_logs")
                                && let Some(logs) = logs.as_string()
                            {
                                sub.list_member("Logs:");
                                sub.sublist(|sub_sub| {
                                    sub_sub.set_symbol(sub_sub_bullet);
                                    for line in logs.lines() {
                                        sub_sub.list_member(line);
                                    }
                                });
                            }
                            sub.list_member(format!("Run started at: {start}"));
                            sub.list_member(format!("Run exited at: {exit}"));
                            sub.list_member(format!(
                                "Memory used: {}",
                                cast_size_in_bytes_up(mem as u64)
                            ));
                            sub.list_member(format!("CPU seconds: {cpu}"));
                            sub.list_member(format!("Load state: {loadstate}"));
                            sub.list_member(format!("Active state: {activestate}"));
                            sub.list_member(format!("Sub state: {substate}"));
                        }
                    });
                }
            });
        });
    });
    let tmp = mawu::read::json(&env.repo_list_path)?;
    let tracking = tmp
        .as_object()
        .ok_or(ArgosError::Cli("Tracking not an object!".to_string()))?;
    let git_root = tracking
        .get("git_root")
        .ok_or(ArgosError::Cli(
            "Missing 'git_root' from configuration file!".to_string(),
        ))?
        .as_string()
        .ok_or(ArgosError::Cli("'git_root' not a string!".to_string()))?;
    layouter.line(format!("Git root: {git_root}"));
    let all_tracked_repos = tracking
        .get("repos")
        .ok_or(ArgosError::Cli(
            "Missing 'repos' from configuration file!".to_string(),
        ))?
        .into_array()
        .ok_or(ArgosError::Cli("'repos' not an array!".to_string()))?;
    layouter.line(format!(
        "Tracking: {} repositories",
        all_tracked_repos.len()
    ));
    Ok((layouter.render_with_valid_utf(thoth), all_tracked_repos))
}

fn generate_enumerated_status(
    layouter: &mut TextLayouter,
    thoth: &Thoth,
    env: &mut Environment,
    all_tracked_repos: &Array,
) -> ArgosResult<String> {
    layouter.clear();
    let dir = read_dir(&env.repo_list_path)
        .map_err(|err| ArgosError::Cli(format!("Cannot generate status.\nError: '{err:#?}'")))?;
    let mut passing: usize = 0;
    let mut failing: usize = 0;
    let mut never_run: usize = 0;
    let mut not_run_last_month: usize = 0;
    let mut utc_now = Utc::now();
    utc_now.with_auto_offset();
    let mut all_seen: HashSet<String> = HashSet::new();
    for inner in dir {
        if let Ok(inner) = inner {
            let meta = inner.metadata().map_err(|err| {
                ArgosError::Cli(format!("Cannot generate status.\nError: '{err:#?}'"))
            })?;
            if meta.is_file() {
                if inner.path().ends_with(".xff") {
                    let file = nabu::serde::read(inner.path())?;
                    let obj = file.as_object().ok_or(ArgosError::Cli(
                        "State not stored as Xff Object.".to_string(),
                    ))?;
                    if let Some(result) = obj.get("all_succeeded")
                        && let Some(result) = result.as_boolean()
                    {
                        let cdt = meta.created().map_err(|err| {
                            ArgosError::Cli(format!("Cannot generate status.\nError: '{err:#?}'"))
                        })?;
                        let dt = Utc::from_ymd_hms(1970, 1, 1, 0, 0, 0)
                            + (cdt.duration_since(SystemTime::UNIX_EPOCH).map_err(|err| {
                                ArgosError::Cli(format!(
                                    "Cannot generate status.\nError: '{err:#?}'"
                                ))
                            }))?;
                        if utc_now - dt > Duration::from_hours(24 * 30) {
                            not_run_last_month += 1;
                        } else {
                            if *result {
                                passing += 1;
                            } else {
                                failing += 1;
                            }
                        }
                    } else {
                        return Err(ArgosError::Cli(
                            "Project state does not contain overall status.".to_string(),
                        ));
                    }
                    let name = inner.file_name().to_string_lossy().to_string();
                    if all_seen.insert(name.clone()) {
                        return Err(ArgosError::Cli(format!(
                            "'{name}' has more than one tracking file!"
                        )));
                    }
                }
            }
        }
    }
    for tracked in all_tracked_repos {
        if !all_seen.contains(&tracked.to_string()) {
            never_run += 1;
        }
    }
    debug_assert!(
        (passing + failing + never_run + not_run_last_month) == all_tracked_repos.len(),
        "There should be the same amount of projects with some kind of status as there are tracked projects in total."
    );
    layouter.line(format!(
        "Passing: {passing} | Failing: {failing} | Never run: {never_run}"
    ));
    if not_run_last_month > 0 {
        layouter.line(format!("{not_run_last_month} projects have not been integrated in the last 30 days. This may point to a configuration issue."));
    } else {
        layouter.line("All projects have been integrated in the last 30 days.");
    }
    Ok(layouter.render_with_valid_utf(thoth))
}

/// Takes a path to a directory, returns the path of the most recent one, if there is a file in the
/// passed directory.
fn most_recent_file<P: AsRef<Path>>(dir: P) -> std::io::Result<Option<PathBuf>> {
    let newest = most_recent_files(dir)?;
    if let Some(newest) = newest
        && !newest.is_empty()
    {
        Ok(Some(newest[0].clone()))
    } else {
        Ok(None)
    }
}

/// Takes a path to a directory, returns all paths contained sorted by creation time. Newest first
fn most_recent_files<P: AsRef<Path>>(dir: P) -> std::io::Result<Option<Vec<PathBuf>>> {
    let mut newest = read_dir(dir)?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            if meta.is_file() {
                let modified = meta.modified().ok()?;
                Some((entry.path(), modified))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    newest.sort_by_key(|&(_, modified)| modified);
    let newest: Vec<PathBuf> = newest.iter().map(|(path, _)| path.clone()).collect();

    Ok(Some(newest))
}

fn exec_and_parse() -> ArgosResult<Object> {
    let mut obj = Object::new();
    obj.insert("next_run", exec_systemctl_next_run()?);
    for line in exec_show_systemctl()?.lines() {
        if let Some((before, after)) = line.split_once('=') {
            let before = before.trim().to_lowercase();
            let after = after.trim();
            match before.as_str() {
                "result" => {
                    if after == "success" {
                        obj.insert("result", xff!("OK"));
                    } else {
                        obj.insert("result", xff!("FAIL"));
                        obj.insert("result_reason", xff!(after));
                    };
                }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
