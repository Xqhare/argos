use std::fmt::Write as _;

use athena::text_layouter::{
    TextLayouter,
    bullet_chars::unicode::{BULLET, TRIANGULAR_BULLET, WHITE_BULLET},
};
use thoth::Thoth;

use crate::{
    cli::status::utils::{
        GeneralStatus, OutputFormat, OutputTarget, ProjectStatus, RunRecord, StatusOptions,
        StatusReport,
        data::{write_directory, write_single_file},
    },
    error::ArgosResult,
    utils::cast_size_in_bytes_up,
};
pub fn emit_report(
    opts: &StatusOptions,
    report: &StatusReport,
    history_mode: bool,
    layouter: &mut TextLayouter,
    thoth: &Thoth,
) -> ArgosResult<()> {
    match &opts.target {
        OutputTarget::StdOut => {
            let rendered = render_full_report_text(
                layouter,
                thoth,
                report,
                history_mode,
                opts.failing_only,
                OutputFormat::Terminal,
            );
            print!("{rendered}");
            Ok(())
        }
        OutputTarget::File(path) => write_single_file(
            path,
            opts.format,
            report,
            history_mode,
            opts.failing_only,
            layouter,
            thoth,
        ),
        OutputTarget::Directory(dir) => {
            write_directory(dir, opts.format, report, history_mode, layouter, thoth)
        }
    }
}

fn bullet_set(format: OutputFormat) -> (char, char, char) {
    if matches!(format, OutputFormat::Txt | OutputFormat::Md) {
        ('-', '*', '+')
    } else {
        (BULLET, TRIANGULAR_BULLET, WHITE_BULLET)
    }
}

pub fn render_full_report_text(
    layouter: &mut TextLayouter,
    thoth: &Thoth,
    report: &StatusReport,
    history_mode: bool,
    failing_only: bool,
    format: OutputFormat,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(general) = &report.general {
        parts.push(render_general_text(layouter, thoth, general, format));
    }

    if !report.projects.is_empty() {
        for project in &report.projects {
            parts.push(render_project_text(
                layouter,
                thoth,
                project,
                history_mode,
                format,
            ));
        }
    } else if failing_only {
        layouter.clear();
        layouter.line("No failing projects.");
        parts.push(layouter.render_with_valid_utf(thoth));
    }

    if parts.is_empty() {
        return String::new();
    }

    if format == OutputFormat::Md {
        parts.join("\n")
    } else {
        layouter.clear();
        layouter.separator();
        let sep = layouter.render_with_valid_utf(thoth);
        parts.join(&sep)
    }
}

pub fn render_general_text(
    layouter: &mut TextLayouter,
    thoth: &Thoth,
    general: &GeneralStatus,
    format: OutputFormat,
) -> String {
    layouter.clear();
    let (main_bullet, sub_bullet, sub_sub_bullet) = bullet_set(format);
    let svc = &general.service;

    if format == OutputFormat::Md {
        layouter.header("Argos Status");
        layouter.blank_line();
        layouter.header_with_depth("Service", 2);
    } else {
        layouter.line("Service:");
    }

    layouter.indented(|ind| {
        ind.list(|list| {
            list.set_symbol(main_bullet);
            if svc.available {
                let last_run = svc.result.as_deref().unwrap_or("unknown");
                list.list_member(format!("Last run: {last_run}"));
                list.sublist(|sub| {
                    sub.set_symbol(sub_bullet);
                    if let Some(reason) = &svc.result_reason {
                        sub.list_member(format!("Failure reason: {reason}"));
                    }
                    if let Some(logs) = &svc.active_logs {
                        sub.list_member("Logs:");
                        sub.sublist(|sub_sub| {
                            sub_sub.set_symbol(sub_sub_bullet);
                            for line in logs.lines() {
                                sub_sub.list_member(line);
                            }
                        });
                    } else if let Some(err) = &svc.logs_error {
                        sub.list_member(format!("Logs unavailable: {err}"));
                    }
                    if let Some(start) = &svc.start {
                        sub.list_member(format!("Run started at: {start}"));
                    }
                    if let Some(exit) = &svc.exit {
                        sub.list_member(format!("Run exited at: {exit}"));
                    }
                    if let Some(next_run) = &svc.next_run {
                        sub.list_member(format!("Next run at: {next_run}"));
                    }
                    if let Some(mem) = svc.memory_bytes {
                        sub.list_member(format!("Memory used: {}", cast_size_in_bytes_up(mem)));
                    }
                    if let Some(cpu_ns) = svc.cpu_nsec {
                        #[allow(clippy::cast_precision_loss)]
                        let cpu_secs = (cpu_ns as f64) / 1_000_000_000.0;
                        sub.list_member(format!("CPU time: {cpu_secs:.3}s"));
                    }
                    if let Some(load) = &svc.load_state {
                        sub.list_member(format!("Load state: {load}"));
                    }
                    if let Some(active) = &svc.active_state {
                        sub.list_member(format!("Active state: {active}"));
                    }
                    if let Some(sub_state) = &svc.sub_state {
                        sub.list_member(format!("Sub state: {sub_state}"));
                    }
                });
            } else {
                let reason = svc
                    .unavailable_reason
                    .as_deref()
                    .unwrap_or("systemd service unavailable");
                list.list_member(format!("Unavailable: {reason}"));
            }
        });
    });

    layouter.blank_line();
    layouter.line(format!("Git root: {}", general.git_root));
    layouter.line(format!("Tracking: {} repositories", general.tracked_count));
    layouter.blank_line();
    layouter.line(format!(
        "Passing: {} | Failing: {} | Never run: {}",
        general.passing, general.failing, general.never_run
    ));
    if general.not_run_last_month > 0 {
        layouter.line(format!(
            "{} projects have not been integrated in the last 30 days. This may point to a configuration issue.",
            general.not_run_last_month
        ));
    } else {
        layouter.line("All active projects have been integrated in the last 30 days.");
    }

    layouter.render_with_valid_utf(thoth)
}

pub fn render_project_text(
    layouter: &mut TextLayouter,
    thoth: &Thoth,
    project: &ProjectStatus,
    history_mode: bool,
    format: OutputFormat,
) -> String {
    layouter.clear();
    let (main_bullet, sub_bullet, _) = bullet_set(format);

    if format == OutputFormat::Md {
        layouter.header_with_depth(&project.name, 2);
    } else {
        layouter.line(format!("Project: {}", project.name));
    }

    if history_mode {
        render_project_history_lines(layouter, &project.history, main_bullet);
        return layouter.render_with_valid_utf(thoth);
    }

    match &project.latest {
        None => {
            layouter.indented(|ind| {
                ind.list(|list| {
                    list.set_symbol(main_bullet);
                    list.list_member("Status: Never run");
                });
            });
        }
        Some(record) => {
            let status_label = if record.all_succeeded {
                "Passing"
            } else {
                "Failing"
            };
            layouter.indented(|ind| {
                ind.list(|list| {
                    list.set_symbol(main_bullet);
                    list.list_member(format!("Status: {status_label}"));
                    if let Some(ts) = &record.last_run_rfc3339 {
                        list.list_member(format!("Last run: {ts}"));
                    }
                    if record.hash.is_some() {
                        list.list_member(format!("Commit: {}", record.short_hash()));
                    }
                    if !record.steps.is_empty() {
                        list.list_member("Steps:");
                        list.sublist(|sub| {
                            sub.set_symbol(sub_bullet);
                            for step in &record.steps {
                                let label = if step.success { "OK" } else { "FAIL" };
                                sub.list_member(format!("{}: {label}", step.name));
                            }
                        });
                    }
                    if !record.all_succeeded {
                        if let Some(err) = &record.setup_error {
                            list.list_member("Setup error:");
                            list.sublist(|sub| {
                                sub.set_symbol(sub_bullet);
                                for line in err.lines() {
                                    sub.list_member(line);
                                }
                            });
                        }
                        if let Some(err) = &record.first_failed_command {
                            list.list_member("Failure details:");
                            list.sublist(|sub| {
                                sub.set_symbol(sub_bullet);
                                for line in err.lines() {
                                    sub.list_member(line);
                                }
                            });
                        } else if record.setup_error.is_none()
                            && let Some(err) = record.primary_error()
                        {
                            list.list_member("Failure details:");
                            list.sublist(|sub| {
                                sub.set_symbol(sub_bullet);
                                for line in err.lines() {
                                    sub.list_member(line);
                                }
                            });
                        }
                    }
                });
            });
        }
    }

    layouter.render_with_valid_utf(thoth)
}

fn render_project_history_lines(
    layouter: &mut TextLayouter,
    history: &[RunRecord],
    main_bullet: char,
) {
    layouter.indented(|ind| {
        ind.list(|list| {
            list.set_symbol(main_bullet);
            if history.is_empty() {
                list.list_member("No historical runs recorded.");
            } else {
                for run in history {
                    let ts = run.last_run_rfc3339.as_deref().unwrap_or("unknown");
                    let status_label = if run.all_succeeded { "OK" } else { "FAIL" };
                    let mut summary = format!("{ts} | {} | {status_label}", run.short_hash());
                    if !run.all_succeeded {
                        let failed = run.failed_steps();
                        if !failed.is_empty() {
                            let _ = write!(summary, " | failed: {}", failed.join(", "));
                        } else if run.setup_error.is_some() {
                            summary.push_str(" | setup error");
                        } else if run.first_failed_command.is_some() {
                            summary.push_str(" | dependency or pipeline failure");
                        }
                    }
                    list.list_member(summary);
                }
            }
        });
    });
}
