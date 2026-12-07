use std::{fs::create_dir_all, path::Path};

use athena::text_layouter::TextLayouter;
use mawu::{MawuContents, MawuValue};
use nabu::{Array, Object, Table, XffValue, xff};
use thoth::Thoth;

use crate::{
    cli::status::utils::{
        GeneralStatus, OutputFormat, ProjectStatus, RunRecord, ServiceStatus, StatusReport,
        render::{render_full_report_text, render_general_text, render_project_text},
    },
    error::{ArgosError, ArgosResult},
};

fn service_to_xff(svc: &ServiceStatus) -> Object {
    let mut obj = Object::new();
    obj.insert("available", xff!(svc.available));
    if let Some(reason) = &svc.unavailable_reason {
        obj.insert("unavailable_reason", xff!(reason.clone()));
    }
    if let Some(res) = &svc.result {
        obj.insert("result", xff!(res.clone()));
    }
    if let Some(reason) = &svc.result_reason {
        obj.insert("result_reason", xff!(reason.clone()));
    }
    if let Some(start) = &svc.start {
        obj.insert("start", xff!(start.clone()));
    }
    if let Some(exit) = &svc.exit {
        obj.insert("exit", xff!(exit.clone()));
    }
    if let Some(next_run) = &svc.next_run {
        obj.insert("next_run", xff!(next_run.clone()));
    }
    if let Some(mem) = svc.memory_bytes {
        obj.insert("memory_bytes", xff!(mem));
    }
    if let Some(cpu_ns) = svc.cpu_nsec {
        obj.insert("cpu_nsec", xff!(cpu_ns));
    }
    if let Some(load) = &svc.load_state {
        obj.insert("load_state", xff!(load.clone()));
    }
    if let Some(active) = &svc.active_state {
        obj.insert("active_state", xff!(active.clone()));
    }
    if let Some(sub) = &svc.sub_state {
        obj.insert("sub_state", xff!(sub.clone()));
    }
    if let Some(logs) = &svc.active_logs {
        obj.insert("active_logs", xff!(logs.clone()));
    }
    if let Some(err) = &svc.logs_error {
        obj.insert("logs_error", xff!(err.clone()));
    }
    obj
}

fn general_to_xff(general: &GeneralStatus) -> Object {
    let mut obj = Object::new();
    obj.insert("service", XffValue::from(service_to_xff(&general.service)));
    obj.insert("git_root", xff!(general.git_root.clone()));
    obj.insert("tracking", xff!(general.tracked_count));
    obj.insert("passing", xff!(general.passing));
    obj.insert("failing", xff!(general.failing));
    obj.insert("never_run", xff!(general.never_run));
    obj.insert("not_run_last_month", xff!(general.not_run_last_month));
    obj
}

fn run_record_to_xff(rec: &RunRecord) -> Object {
    let mut obj = Object::new();
    obj.insert("all_succeeded", xff!(rec.all_succeeded));
    if let Some(ts) = &rec.last_run_rfc3339 {
        obj.insert("last_run", xff!(ts.clone()));
    }
    if let Some(hash) = &rec.hash {
        obj.insert("hash", xff!(hash.clone()));
    }
    if let Some(err) = &rec.setup_error {
        obj.insert("setup_error", xff!(err.clone()));
    }
    if let Some(err) = &rec.first_failed_command {
        obj.insert("first_failed_command", xff!(err.clone()));
    }
    if !rec.steps.is_empty() {
        let mut steps_arr = Array::with_capacity(rec.steps.len());
        for step in &rec.steps {
            let mut step_obj = Object::new();
            step_obj.insert("name", xff!(step.name.clone()));
            step_obj.insert("success", xff!(step.success));
            step_obj.insert("output", xff!(step.output.clone()));
            steps_arr.push(XffValue::from(step_obj));
        }
        obj.insert("steps", XffValue::from(steps_arr));
    }
    obj
}

fn project_to_xff(project: &ProjectStatus, history_mode: bool) -> Object {
    let mut obj = Object::new();
    obj.insert("name", xff!(project.name.clone()));
    if history_mode {
        let mut hist_arr = Array::with_capacity(project.history.len());
        for rec in &project.history {
            hist_arr.push(XffValue::from(run_record_to_xff(rec)));
        }
        obj.insert("history", XffValue::from(hist_arr));
    } else if let Some(latest) = &project.latest {
        obj.insert(
            "status",
            xff!(if latest.all_succeeded {
                "passing"
            } else {
                "failing"
            }),
        );
        obj.insert("latest", XffValue::from(run_record_to_xff(latest)));
    } else {
        obj.insert("status", xff!("never_run"));
    }
    obj
}

fn report_to_xff(report: &StatusReport, history_mode: bool) -> Object {
    let mut root = Object::new();
    if let Some(general) = &report.general {
        root.insert("general", XffValue::from(general_to_xff(general)));
    }
    if !report.projects.is_empty() {
        let mut projects_arr = Array::with_capacity(report.projects.len());
        for project in &report.projects {
            projects_arr.push(XffValue::from(project_to_xff(project, history_mode)));
        }
        root.insert("projects", XffValue::from(projects_arr));
    }
    root
}

fn general_to_csv_table(general: &GeneralStatus) -> Table {
    Table {
        columns: vec![
            "git_root".to_string(),
            "tracking".to_string(),
            "passing".to_string(),
            "failing".to_string(),
            "never_run".to_string(),
            "not_run_last_month".to_string(),
            "service_result".to_string(),
            "service_active".to_string(),
            "service_next_run".to_string(),
        ],
        rows: vec![vec![
            xff!(general.git_root.clone()),
            xff!(general.tracked_count),
            xff!(general.passing),
            xff!(general.failing),
            xff!(general.never_run),
            xff!(general.not_run_last_month),
            xff!(
                general
                    .service
                    .result
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string())
            ),
            xff!(
                general
                    .service
                    .active_state
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string())
            ),
            xff!(general.service.next_run.clone().unwrap_or_default()),
        ]],
    }
}

fn projects_to_csv_table(projects: &[ProjectStatus], history_mode: bool) -> Table {
    if history_mode {
        let mut rows = Vec::new();
        for project in projects {
            for run in &project.history {
                rows.push(vec![
                    xff!(project.name.clone()),
                    xff!(run.last_run_rfc3339.clone().unwrap_or_default()),
                    xff!(run.short_hash().to_string()),
                    xff!(if run.all_succeeded {
                        "passing"
                    } else {
                        "failing"
                    }),
                    xff!(run.failed_steps().join(";")),
                    xff!(run.primary_error().unwrap_or_default().to_string()),
                ]);
            }
        }
        return Table {
            columns: vec![
                "project".to_string(),
                "last_run".to_string(),
                "hash".to_string(),
                "status".to_string(),
                "failed_steps".to_string(),
                "error".to_string(),
            ],
            rows,
        };
    }

    let mut rows = Vec::with_capacity(projects.len());
    for project in projects {
        match &project.latest {
            None => rows.push(vec![
                xff!(project.name.clone()),
                xff!("never_run"),
                xff!(""),
                xff!(""),
                xff!(""),
                xff!(""),
            ]),
            Some(run) => rows.push(vec![
                xff!(project.name.clone()),
                xff!(if run.all_succeeded {
                    "passing"
                } else {
                    "failing"
                }),
                xff!(run.last_run_rfc3339.clone().unwrap_or_default()),
                xff!(run.short_hash().to_string()),
                xff!(run.failed_steps().join(";")),
                xff!(run.primary_error().unwrap_or_default().to_string()),
            ]),
        }
    }
    Table {
        columns: vec![
            "project".to_string(),
            "status".to_string(),
            "last_run".to_string(),
            "hash".to_string(),
            "failed_steps".to_string(),
            "error".to_string(),
        ],
        rows,
    }
}

fn single_project_to_csv_table(project: &ProjectStatus, history_mode: bool) -> Table {
    if history_mode {
        return projects_to_csv_table(std::slice::from_ref(project), true);
    }

    let mut rows = Vec::new();
    match &project.latest {
        None => rows.push(vec![
            xff!(project.name.clone()),
            xff!("never_run"),
            xff!(""),
            xff!(""),
            xff!(""),
            xff!(""),
            xff!(""),
        ]),
        Some(run) => {
            let status = if run.all_succeeded {
                "passing"
            } else {
                "failing"
            };
            let last_run = run.last_run_rfc3339.clone().unwrap_or_default();
            let hash = run.short_hash().to_string();
            if run.steps.is_empty() {
                rows.push(vec![
                    xff!(project.name.clone()),
                    xff!(status),
                    xff!(last_run),
                    xff!(hash),
                    xff!(""),
                    xff!(run.all_succeeded),
                    xff!(run.primary_error().unwrap_or_default().to_string()),
                ]);
            } else {
                for step in &run.steps {
                    rows.push(vec![
                        xff!(project.name.clone()),
                        xff!(status),
                        xff!(last_run.clone()),
                        xff!(hash.clone()),
                        xff!(step.name.clone()),
                        xff!(step.success),
                        xff!(step.output.clone()),
                    ]);
                }
            }
        }
    }

    Table {
        columns: vec![
            "project".to_string(),
            "status".to_string(),
            "last_run".to_string(),
            "hash".to_string(),
            "step".to_string(),
            "step_success".to_string(),
            "output".to_string(),
        ],
        rows,
    }
}

fn ensure_parent_dir(path: &Path) -> ArgosResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_all(parent).map_err(|err| {
            ArgosError::Cli(format!(
                "Failed to create parent directory '{}': {err}",
                parent.display()
            ))
        })?;
    }
    Ok(())
}

fn write_object_file(path: &Path, format: OutputFormat, obj: Object) -> ArgosResult<()> {
    ensure_parent_dir(path)?;
    match format {
        OutputFormat::Json => {
            mawu::write_pretty(path, MawuContents::Json(XffValue::from(obj)), 2)?;
            Ok(())
        }
        OutputFormat::Toml => {
            mawu::write_pretty(path, MawuContents::Toml(xff!(obj)), 4)?;
            Ok(())
        }
        OutputFormat::Xff => {
            nabu::serde::write(path, XffValue::from(obj))?;
            Ok(())
        }
        _ => unreachable!("write_object_file called with non-object format"),
    }
}

fn write_csv_file(path: &Path, table: Table) -> ArgosResult<()> {
    ensure_parent_dir(path)?;
    mawu::write_pretty(path, MawuContents::Csv(MawuValue::Table(table)), 0)?;
    Ok(())
}

fn write_text_file(path: &Path, content: &str) -> ArgosResult<()> {
    ensure_parent_dir(path)?;
    std::fs::write(path, content)
        .map_err(|err| ArgosError::Cli(format!("Failed to write file '{}': {err}", path.display())))
}

pub fn write_single_file(
    path: &Path,
    format: OutputFormat,
    report: &StatusReport,
    history_mode: bool,
    failing_only: bool,
    layouter: &mut TextLayouter,
    thoth: &Thoth,
) -> ArgosResult<()> {
    match format {
        OutputFormat::Terminal | OutputFormat::Txt | OutputFormat::Md => {
            let content = render_full_report_text(
                layouter,
                thoth,
                report,
                history_mode,
                failing_only,
                format,
            );
            write_text_file(path, &content)
        }
        OutputFormat::Json | OutputFormat::Toml | OutputFormat::Xff => {
            write_object_file(path, format, report_to_xff(report, history_mode))
        }
        OutputFormat::Csv => {
            let table = if !report.projects.is_empty() || failing_only {
                projects_to_csv_table(&report.projects, history_mode)
            } else if let Some(general) = &report.general {
                general_to_csv_table(general)
            } else {
                projects_to_csv_table(&report.projects, history_mode)
            };
            write_csv_file(path, table)
        }
    }
}

pub fn write_directory(
    dir: &Path,
    format: OutputFormat,
    report: &StatusReport,
    history_mode: bool,
    layouter: &mut TextLayouter,
    thoth: &Thoth,
) -> ArgosResult<()> {
    create_dir_all(dir).map_err(|err| {
        ArgosError::Cli(format!(
            "Failed to create output directory '{}': {err}",
            dir.display()
        ))
    })?;
    let ext = format.extension();

    if let Some(general) = &report.general {
        let general_path = dir.join(format!("general.{ext}"));
        match format {
            OutputFormat::Terminal | OutputFormat::Txt | OutputFormat::Md => {
                let text = render_general_text(layouter, thoth, general, format);
                write_text_file(&general_path, &text)?;
            }
            OutputFormat::Json | OutputFormat::Toml | OutputFormat::Xff => {
                write_object_file(&general_path, format, general_to_xff(general))?;
            }
            OutputFormat::Csv => {
                write_csv_file(&general_path, general_to_csv_table(general))?;
            }
        }
    }

    for project in &report.projects {
        let project_path = dir.join(format!("{}.{ext}", project.name));
        match format {
            OutputFormat::Terminal | OutputFormat::Txt | OutputFormat::Md => {
                let text = render_project_text(layouter, thoth, project, history_mode, format);
                write_text_file(&project_path, &text)?;
            }
            OutputFormat::Json | OutputFormat::Toml | OutputFormat::Xff => {
                write_object_file(&project_path, format, project_to_xff(project, history_mode))?;
            }
            OutputFormat::Csv => {
                write_csv_file(
                    &project_path,
                    single_project_to_csv_table(project, history_mode),
                )?;
            }
        }
    }

    Ok(())
}
