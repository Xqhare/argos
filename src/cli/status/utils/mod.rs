use std::{
    fs::read_dir,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use horae::Utc;
use mawu::XffValue;
use nabu::Object;

use crate::{
    cli::get_repo_list_or_projects,
    env::Environment,
    error::{ArgosError, ArgosResult},
};

pub mod data;
pub mod render;

const MAX_HISTORY_ENTRIES: usize = 100;
const STALE_DAYS_SECS: u64 = 60 * 60 * 24 * 30;
const CANONICAL_STEP_ORDER: [&str; 9] = [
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Terminal,
    Txt,
    Md,
    Toml,
    Json,
    Csv,
    Xff,
}

impl OutputFormat {
    fn from_name(name: &str) -> ArgosResult<Self> {
        match name.to_lowercase().as_str() {
            "txt" => Ok(Self::Txt),
            "md" => Ok(Self::Md),
            "toml" => Ok(Self::Toml),
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            "xff" => Ok(Self::Xff),
            _ => Err(ArgosError::Cli(format!(
                "Passed value '{name}' is not a supported format."
            ))),
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Terminal | Self::Txt => "txt",
            Self::Md => "md",
            Self::Toml => "toml",
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Xff => "xff",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputTarget {
    StdOut,
    File(PathBuf),
    Directory(PathBuf),
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct StatusOptions {
    explicit_projects: bool,
    projects: Vec<String>,
    failing_only: bool,
    full: bool,
    pub(super) check: bool,
    pub(super) history: Option<usize>,
    target: OutputTarget,
    format: OutputFormat,
}

pub fn parse_status_options(
    cli: &eshu::Cli<'_>,
    env: &mut Environment,
) -> ArgosResult<StatusOptions> {
    let explicit_projects = cli.is_flag_entered("project");
    let projects_arr = get_repo_list_or_projects(cli, env);
    let mut projects = Vec::with_capacity(projects_arr.len());
    for entry in projects_arr {
        projects.push(entry.into_string().ok_or_else(|| {
            ArgosError::XffValue("Repo array must contain only strings.".to_string())
        })?);
    }

    let failing_only = cli.is_flag_entered("failing");
    let full = cli.is_flag_entered("full");
    let check = cli.is_flag_entered("check");

    let history = if let Some(val) = get_single_flag_value(cli, "history")? {
        Some(parse_history_limit(&val)?)
    } else {
        None
    };

    let file_arg = get_single_flag_value(cli, "file")?;
    let dir_arg = get_single_flag_value(cli, "directory")?;
    let format_arg = get_single_flag_value(cli, "format")?;

    let (target, format) = resolve_target_and_format(
        file_arg.as_deref(),
        dir_arg.as_deref(),
        format_arg.as_deref(),
        check,
    )?;

    Ok(StatusOptions {
        explicit_projects,
        projects,
        failing_only,
        full,
        check,
        history,
        target,
        format,
    })
}

fn get_single_flag_value(cli: &eshu::Cli<'_>, flag_name: &str) -> ArgosResult<Option<String>> {
    if let Some(store) = cli.get_flag_store(flag_name) {
        if let Some(values) = store.as_value()
            && !values.is_empty()
        {
            if values.len() > 1 {
                return Err(ArgosError::Cli(format!(
                    "Flag '--{flag_name}' accepts only a single value, got {} values.",
                    values.len()
                )));
            }
            Ok(Some(values[0].clone()))
        } else {
            Err(ArgosError::Cli(format!(
                "Flag '--{flag_name}' requires a value."
            )))
        }
    } else {
        Ok(None)
    }
}

pub fn parse_history_limit(raw: &str) -> ArgosResult<usize> {
    let n = raw.parse::<usize>().map_err(|err| {
        ArgosError::Cli(format!(
            "Cannot parse '--history' value '{raw}' into a positive integer: {err}"
        ))
    })?;
    if n == 0 || n > MAX_HISTORY_ENTRIES {
        return Err(ArgosError::Cli(format!(
            "'--history' value must be between 1 and {MAX_HISTORY_ENTRIES}, got {n}."
        )));
    }
    Ok(n)
}

pub fn resolve_target_and_format(
    file_arg: Option<&str>,
    dir_arg: Option<&str>,
    format_arg: Option<&str>,
    check: bool,
) -> ArgosResult<(OutputTarget, OutputFormat)> {
    if check && (file_arg.is_some() || dir_arg.is_some() || format_arg.is_some()) {
        return Err(ArgosError::Cli(
            "'--check' cannot be combined with '--file', '--directory', or '--format'.".to_string(),
        ));
    }

    if file_arg.is_some() && dir_arg.is_some() {
        return Err(ArgosError::Cli(
            "Cannot use '--file' and '--directory' together.".to_string(),
        ));
    }

    let explicit_format = match format_arg {
        Some(f) => Some(OutputFormat::from_name(f)?),
        None => None,
    };

    if let Some(file_str) = file_arg {
        let path = PathBuf::from(file_str);
        let ext = path.extension().and_then(|e| e.to_str()).ok_or_else(|| {
            ArgosError::Cli(format!(
                "'--file' path '{file_str}' must include a file extension (e.g. .md, .txt, .json, .toml, .csv, .xff)."
            ))
        })?;
        let format = match explicit_format {
            Some(fmt) => fmt,
            None => OutputFormat::from_name(ext)?,
        };
        Ok((OutputTarget::File(path), format))
    } else if let Some(dir_str) = dir_arg {
        let path = PathBuf::from(dir_str);
        if path.extension().is_some() {
            return Err(ArgosError::Cli(format!(
                "'--directory' path '{dir_str}' must be a directory path without a file extension."
            )));
        }
        let format = explicit_format.unwrap_or(OutputFormat::Md);
        Ok((OutputTarget::Directory(path), format))
    } else {
        if explicit_format.is_some() {
            return Err(ArgosError::Cli(
                "'--format' can only be used together with '--file' or '--directory'.".to_string(),
            ));
        }
        Ok((OutputTarget::StdOut, OutputFormat::Terminal))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceStatus {
    pub(super) available: bool,
    pub(super) unavailable_reason: Option<String>,
    pub(super) result: Option<String>,
    pub(super) result_reason: Option<String>,
    pub(super) start: Option<String>,
    pub(super) exit: Option<String>,
    pub(super) next_run: Option<String>,
    pub(super) memory_bytes: Option<u64>,
    pub(super) cpu_nsec: Option<u64>,
    pub(super) load_state: Option<String>,
    pub(super) active_state: Option<String>,
    pub(super) sub_state: Option<String>,
    pub(super) active_logs: Option<String>,
    pub(super) logs_error: Option<String>,
}

impl ServiceStatus {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            unavailable_reason: Some(reason.into()),
            result: None,
            result_reason: None,
            start: None,
            exit: None,
            next_run: None,
            memory_bytes: None,
            cpu_nsec: None,
            load_state: None,
            active_state: None,
            sub_state: None,
            active_logs: None,
            logs_error: None,
        }
    }

    pub fn is_failed(&self) -> bool {
        if !self.available {
            return false;
        }
        let active_failed = self
            .active_state
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("failed"));
        let result_failed = self.result.as_deref() == Some("FAIL");
        active_failed || result_failed
    }
}

#[derive(Debug, Clone)]
pub struct GeneralStatus {
    pub(super) service: ServiceStatus,
    pub(super) git_root: String,
    pub(super) tracked_count: usize,
    pub(super) passing: usize,
    pub(super) failing: usize,
    pub(super) never_run: usize,
    pub(super) not_run_last_month: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepResult {
    pub(super) name: String,
    pub(super) success: bool,
    pub(super) output: String,
}

#[derive(Debug, Clone)]
pub struct RunRecord {
    pub(super) all_succeeded: bool,
    pub(super) last_run_unix: Option<f64>,
    pub(super) last_run_rfc3339: Option<String>,
    pub(super) hash: Option<String>,
    pub(super) first_failed_command: Option<String>,
    pub(super) setup_error: Option<String>,
    pub(super) steps: Vec<StepResult>,
}

impl RunRecord {
    pub fn short_hash(&self) -> &str {
        match self.hash.as_deref() {
            Some(h) if h.len() > 7 => &h[..7],
            Some(h) if !h.is_empty() => h,
            _ => "unknown",
        }
    }

    pub fn failed_steps(&self) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| !s.success)
            .map(|s| s.name.as_str())
            .collect()
    }

    pub fn primary_error(&self) -> Option<&str> {
        if let Some(err) = self.setup_error.as_deref()
            && !err.trim().is_empty()
        {
            return Some(err);
        }
        if let Some(err) = self.first_failed_command.as_deref()
            && !err.trim().is_empty()
        {
            return Some(err);
        }
        self.steps
            .iter()
            .find(|s| !s.success && !s.output.trim().is_empty())
            .map(|s| s.output.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct ProjectStatus {
    pub(super) name: String,
    pub(super) latest: Option<RunRecord>,
    pub(super) history: Vec<RunRecord>,
}

#[derive(Debug, Clone)]
pub struct StatusReport {
    pub(super) general: Option<GeneralStatus>,
    pub(super) projects: Vec<ProjectStatus>,
    pub(super) service_for_check: ServiceStatus,
}

pub fn collect_status_report(opts: &StatusOptions, env: &Environment) -> ArgosResult<StatusReport> {
    let (git_root, all_tracked_repos) = read_tracking_config(&env.repo_list_path)?;
    let include_general = !opts.explicit_projects;
    let include_projects = opts.check
        || opts.full
        || opts.failing_only
        || opts.explicit_projects
        || opts.history.is_some()
        || matches!(opts.target, OutputTarget::Directory(_));

    let service = if include_general || opts.check {
        collect_service_status()
    } else {
        ServiceStatus::unavailable("not queried")
    };

    let general = if include_general && !opts.check {
        Some(collect_general_status(
            &env.argos_repo_tracking_path,
            git_root,
            &all_tracked_repos,
            service.clone(),
            Utc::now(),
        )?)
    } else {
        None
    };

    let mut projects = Vec::new();
    if include_projects {
        for repo in &opts.projects {
            let status = collect_project_status(&env.argos_repo_tracking_path, repo, opts.history)?;
            if opts.failing_only && !opts.check {
                let is_failing = status.latest.as_ref().is_some_and(|r| !r.all_succeeded);
                if !is_failing {
                    continue;
                }
            }
            projects.push(status);
        }
    }

    Ok(StatusReport {
        general,
        projects,
        service_for_check: service,
    })
}

pub fn evaluate_health(report: &StatusReport) -> bool {
    if report.service_for_check.is_failed() {
        return false;
    }
    report
        .projects
        .iter()
        .all(|p| p.latest.as_ref().is_some_and(|r| r.all_succeeded))
}

fn read_tracking_config(repo_list_path: &Path) -> ArgosResult<(String, Vec<String>)> {
    let tmp = mawu::read::json(repo_list_path)?;
    let tracking = tmp
        .as_object()
        .ok_or_else(|| ArgosError::Cli("Tracking config is not an object!".to_string()))?;
    let git_root = tracking
        .get("git_root")
        .ok_or_else(|| ArgosError::Cli("Missing 'git_root' from configuration file!".to_string()))?
        .as_string()
        .ok_or_else(|| ArgosError::Cli("'git_root' is not a string!".to_string()))?
        .clone();
    let repos_arr = tracking
        .get("repos")
        .ok_or_else(|| ArgosError::Cli("Missing 'repos' from configuration file!".to_string()))?
        .as_array()
        .ok_or_else(|| ArgosError::Cli("'repos' is not an array!".to_string()))?;

    let mut repos = Vec::with_capacity(repos_arr.len());
    for repo in repos_arr {
        let name = repo
            .as_string()
            .ok_or_else(|| ArgosError::Cli("Entry in 'repos' is not a string!".to_string()))?;
        repos.push(name.clone());
    }
    Ok((git_root, repos))
}

pub fn collect_general_status(
    tracking_dir: &Path,
    git_root: String,
    all_tracked_repos: &[String],
    service: ServiceStatus,
    utc_now: Utc,
) -> ArgosResult<GeneralStatus> {
    let mut passing: usize = 0;
    let mut failing: usize = 0;
    let mut never_run: usize = 0;
    let mut not_run_last_month: usize = 0;
    let stale_window = Duration::from_secs(STALE_DAYS_SECS);

    for repo in all_tracked_repos {
        let path = tracking_dir.join(format!("{repo}.xff"));
        if !path.is_file() {
            never_run += 1;
            continue;
        }
        let fallback_modified = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        let file = nabu::serde::read(&path)?;
        let obj = file
            .as_object()
            .ok_or_else(|| ArgosError::Cli("State not stored as Xff Object.".to_string()))?;
        let Some(record) = parse_run_record_opt(obj, fallback_modified)? else {
            never_run += 1;
            continue;
        };

        let is_stale = record.last_run_unix.is_some_and(|ts| {
            let run_dt = Utc::from_timestamp(ts);
            run_dt + stale_window < utc_now
        });

        if is_stale {
            not_run_last_month += 1;
        } else if record.all_succeeded {
            passing += 1;
        } else {
            failing += 1;
        }
    }

    debug_assert_eq!(
        passing + failing + never_run + not_run_last_month,
        all_tracked_repos.len(),
        "Tracked project counts must sum to total tracked projects."
    );

    Ok(GeneralStatus {
        service,
        git_root,
        tracked_count: all_tracked_repos.len(),
        passing,
        failing,
        never_run,
        not_run_last_month,
    })
}

pub fn collect_project_status(
    tracking_dir: &Path,
    repo: &str,
    history_limit: Option<usize>,
) -> ArgosResult<ProjectStatus> {
    let latest_path = tracking_dir.join(format!("{repo}.xff"));
    let latest = if latest_path.is_file() {
        let fallback_modified = std::fs::metadata(&latest_path)
            .ok()
            .and_then(|m| m.modified().ok());
        let val = nabu::serde::read(&latest_path)?;
        let obj = val
            .as_object()
            .ok_or_else(|| ArgosError::Cli(format!("State for '{repo}' is not an Xff Object.")))?;
        parse_run_record_opt(obj, fallback_modified)?
    } else {
        None
    };

    let mut history = Vec::new();
    if let Some(limit) = history_limit {
        let history_dir = tracking_dir.join(repo);
        if history_dir.is_dir() {
            let files = most_recent_files(&history_dir).map_err(|err| {
                ArgosError::Cli(format!(
                    "Failed to read history directory for '{repo}': {err}"
                ))
            })?;
            for path in files.into_iter().take(limit) {
                let fallback_modified = std::fs::metadata(&path)
                    .ok()
                    .and_then(|m| m.modified().ok());
                if let Ok(val) = nabu::serde::read(&path)
                    && let Some(obj) = val.as_object()
                    && let Ok(Some(record)) = parse_run_record_opt(obj, fallback_modified)
                {
                    history.push(record);
                }
            }
        }
    }

    Ok(ProjectStatus {
        name: repo.to_string(),
        latest,
        history,
    })
}

fn parse_run_record_opt(
    obj: &Object,
    fallback_modified: Option<SystemTime>,
) -> ArgosResult<Option<RunRecord>> {
    let Some(all_val) = obj.get("all_succeeded") else {
        return Ok(None);
    };
    let all_succeeded = *all_val.as_boolean().ok_or_else(|| {
        ArgosError::Cli("'all_succeeded' in project state is not a boolean.".to_string())
    })?;

    let last_run_unix = obj
        .get("last_run")
        .and_then(extract_unix_seconds)
        .or_else(|| {
            fallback_modified.and_then(|st| {
                st.duration_since(SystemTime::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs_f64())
            })
        });
    let last_run_rfc3339 = last_run_unix.map(|ts| Utc::from_timestamp(ts).to_rfc3339());

    let hash = obj
        .get("hash")
        .and_then(XffValue::as_string)
        .map(ToString::to_string);
    let first_failed_command = obj
        .get("first_failed_command")
        .and_then(XffValue::as_string)
        .map(ToString::to_string);
    let setup_error = obj
        .get("setup_error")
        .and_then(XffValue::as_string)
        .map(ToString::to_string);

    let mut steps = Vec::new();
    for (key, value) in obj {
        if let Some(step_obj) = value.as_object()
            && let Some(success) = step_obj.get("success").and_then(XffValue::as_boolean)
        {
            let output = step_obj
                .get("output")
                .and_then(XffValue::as_string)
                .map(ToString::to_string)
                .unwrap_or_default();
            steps.push(StepResult {
                name: key.clone(),
                success: *success,
                output,
            });
        }
    }

    steps.sort_by(|a, b| {
        let rank = |name: &str| {
            CANONICAL_STEP_ORDER
                .iter()
                .position(|&c| c == name)
                .unwrap_or(CANONICAL_STEP_ORDER.len())
        };
        rank(&a.name)
            .cmp(&rank(&b.name))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(Some(RunRecord {
        all_succeeded,
        last_run_unix,
        last_run_rfc3339,
        hash,
        first_failed_command,
        setup_error,
        steps,
    }))
}

fn extract_unix_seconds(val: &XffValue) -> Option<f64> {
    if let Some(ts) = val.into_unix_timestamp() {
        return Some(ts);
    }
    if let Some(num) = val.as_number() {
        let raw = num.into_f64()?;
        // Legacy JSON/XFF timestamps may be stored in milliseconds.
        if raw > 1_000_000_000_000.0 {
            return Some(raw / 1000.0);
        }
        return Some(raw);
    }
    None
}

/// Takes a path to a directory and returns all `.xff` files sorted by modification time, newest first.
fn most_recent_files<P: AsRef<Path>>(dir: P) -> std::io::Result<Vec<PathBuf>> {
    let mut entries = read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let meta = entry.metadata().ok()?;
            if meta.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("xff"))
            {
                let modified = meta.modified().ok()?;
                Some((path, modified))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    Ok(entries.into_iter().map(|(path, _)| path).collect())
}

fn collect_service_status() -> ServiceStatus {
    let show_output = match exec_show_systemctl() {
        Ok(out) => out,
        Err(err) => return ServiceStatus::unavailable(err.to_string()),
    };

    let next_run = exec_systemctl_next_run().ok().filter(|s| !s.is_empty());
    let preliminary = parse_systemctl_output(&show_output, next_run.clone(), None);

    if preliminary
        .load_state
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("not-found"))
    {
        return ServiceStatus::unavailable("argos.service not installed (LoadState=not-found)");
    }

    let logs = if preliminary
        .active_state
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("failed"))
    {
        Some(exec_query_journalctl_failed_service().map_err(|e| e.to_string()))
    } else {
        None
    };

    parse_systemctl_output(&show_output, next_run, logs)
}

pub fn parse_systemctl_output(
    show_output: &str,
    next_run: Option<String>,
    logs_result: Option<Result<String, String>>,
) -> ServiceStatus {
    let mut status = ServiceStatus {
        available: true,
        unavailable_reason: None,
        result: None,
        result_reason: None,
        start: None,
        exit: None,
        next_run,
        memory_bytes: None,
        cpu_nsec: None,
        load_state: None,
        active_state: None,
        sub_state: None,
        active_logs: None,
        logs_error: None,
    };

    for line in show_output.lines() {
        if let Some((before, after)) = line.split_once('=') {
            let key = before.trim().to_lowercase();
            let val = after.trim();
            match key.as_str() {
                "result" if !val.is_empty() => {
                    if val == "success" {
                        status.result = Some("OK".to_string());
                    } else {
                        status.result = Some("FAIL".to_string());
                        status.result_reason = Some(val.to_string());
                    }
                }
                "execmainstarttimestamp" if !val.is_empty() => {
                    status.start = Some(val.to_string());
                }
                "execmainexittimestamp" if !val.is_empty() => {
                    status.exit = Some(val.to_string());
                }
                "memorypeak" => {
                    status.memory_bytes = parse_optional_u64(val);
                }
                "cpuusagensec" => {
                    status.cpu_nsec = parse_optional_u64(val);
                }
                "loadstate" if !val.is_empty() => {
                    status.load_state = Some(val.to_string());
                }
                "activestate" if !val.is_empty() => {
                    status.active_state = Some(val.to_string());
                }
                "substate" if !val.is_empty() => {
                    status.sub_state = Some(val.to_string());
                }
                _ => {}
            }
        }
    }

    match logs_result {
        Some(Ok(logs)) if !logs.trim().is_empty() => status.active_logs = Some(logs),
        Some(Ok(_)) | None => {}
        Some(Err(err)) => status.logs_error = Some(err),
    }

    status
}

fn parse_optional_u64(raw: &str) -> Option<u64> {
    if raw.is_empty()
        || raw.eq_ignore_ascii_case("[not set]")
        || raw.eq_ignore_ascii_case("infinity")
    {
        return None;
    }
    raw.parse::<u64>().ok()
}

fn exec_query_journalctl_failed_service() -> ArgosResult<String> {
    let proc = std::process::Command::new("journalctl")
        .arg("-u")
        .arg("argos.service")
        .arg("-n")
        .arg("5")
        .arg("--no-pager")
        .arg("-o")
        .arg("cat")
        .output()
        .map_err(|e| ArgosError::SetupProcess(format!("Failed to execute journalctl: {e}")))?;

    if proc.status.success() {
        Ok(String::from_utf8_lossy(&proc.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&proc.stderr).trim().to_string();
        Err(ArgosError::SetupProcess(if stderr.is_empty() {
            "journalctl exited with non-zero status".to_string()
        } else {
            stderr
        }))
    }
}

fn exec_systemctl_next_run() -> ArgosResult<String> {
    let proc = std::process::Command::new("systemctl")
        .arg("show")
        .arg("argos.timer")
        .arg("--no-pager")
        .arg("-p")
        .arg("NextElapseUSecRealtime")
        .output()
        .map_err(|e| ArgosError::SetupProcess(format!("Failed to execute systemctl: {e}")))?;

    if !proc.status.success() {
        let stderr = String::from_utf8_lossy(&proc.stderr).trim().to_string();
        return Err(ArgosError::SetupProcess(format!(
            "Failed to query argos.timer: {stderr}"
        )));
    }
    let tmp = String::from_utf8_lossy(&proc.stdout);
    if let Some((_, date)) = tmp.split_once('=') {
        Ok(date.trim().to_string())
    } else {
        Err(ArgosError::Cli(format!(
            "Unknown return format, does not contain '=': '{tmp}'"
        )))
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
        .map_err(|e| ArgosError::SetupProcess(format!("Failed to execute systemctl: {e}")))?;

    if !proc.status.success() {
        let stderr = String::from_utf8_lossy(&proc.stderr).trim().to_string();
        return Err(ArgosError::SetupProcess(format!(
            "Failed to query argos.service: {stderr}"
        )));
    }
    Ok(String::from_utf8_lossy(&proc.stdout).to_string())
}
