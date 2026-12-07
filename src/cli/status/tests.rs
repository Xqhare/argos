#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        thread,
        time::Duration,
    };

    use athena::text_layouter::{TextLayouter, bullet_chars::unicode::BULLET};
    use eshu::MAX_HELP_TEXT_WIDTH;
    use horae::Utc;
    use mawu::XffValue;
    use nabu::{Object, xff};
    use thoth::Thoth;

    use crate::cli::status::utils::{
        GeneralStatus, OutputFormat, OutputTarget, ProjectStatus, RunRecord, ServiceStatus,
        StatusReport, StepResult, collect_general_status, collect_project_status,
        data::{write_directory, write_single_file},
        evaluate_health, parse_history_limit, parse_systemctl_output,
        render::render_full_report_text,
        resolve_target_and_format,
    };

    fn unique_temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("argos_status_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_step(success: bool, output: &str) -> XffValue {
        let mut obj = Object::new();
        obj.insert("success", xff!(success));
        obj.insert("output", xff!(output));
        XffValue::from(obj)
    }

    fn write_tracking_xff(
        path: &Path,
        all_succeeded: bool,
        last_run_unix: f64,
        hash: &str,
        steps: &[(&str, bool, &str)],
        first_failed: Option<&str>,
        setup_error: Option<&str>,
    ) {
        let mut obj = Object::new();
        obj.insert("all_succeeded", xff!(all_succeeded));
        obj.insert("last_run", XffValue::from_unix_timestamp(last_run_unix));
        obj.insert("hash", xff!(hash));
        for (name, ok, out) in steps {
            obj.insert((*name).to_string(), make_step(*ok, out));
        }
        if let Some(ff) = first_failed {
            obj.insert("first_failed_command", xff!(ff));
        }
        if let Some(se) = setup_error {
            obj.insert("setup_error", xff!(se));
        }
        nabu::serde::write(path, XffValue::from(obj)).unwrap();
    }

    fn sample_service_ok() -> ServiceStatus {
        parse_systemctl_output(
            "Result=success\n\
             ExecMainStartTimestamp=Mon 2026-11-23 18:41:24 CET\n\
             ExecMainExitTimestamp=Mon 2026-11-23 18:42:00 CET\n\
             MemoryPeak=1830912\n\
             CPUUsageNSec=9417000\n\
             LoadState=loaded\n\
             ActiveState=inactive\n\
             SubState=dead\n",
            Some("Tue 2026-11-24 03:00:00 CET".to_string()),
            None,
        )
    }

    #[test]
    fn resolve_target_and_format_validation() {
        // Default stdout
        assert_eq!(
            resolve_target_and_format(None, None, None, false).unwrap(),
            (OutputTarget::StdOut, OutputFormat::Terminal)
        );
        // --format without --file or --directory is rejected
        assert!(resolve_target_and_format(None, None, Some("json"), false).is_err());
        // --file and --directory together is rejected
        assert!(resolve_target_and_format(Some("out.md"), Some("out_dir"), None, false).is_err());
        // --check combined with output flags is rejected
        assert!(resolve_target_and_format(Some("out.md"), None, None, true).is_err());
        assert!(resolve_target_and_format(None, Some("out_dir"), None, true).is_err());
        assert!(resolve_target_and_format(None, None, Some("md"), true).is_err());
        // --file extension detection & --format override
        assert_eq!(
            resolve_target_and_format(Some("/tmp/report.json"), None, None, false).unwrap(),
            (
                OutputTarget::File(PathBuf::from("/tmp/report.json")),
                OutputFormat::Json
            )
        );
        assert_eq!(
            resolve_target_and_format(Some("/tmp/report.txt"), None, Some("toml"), false).unwrap(),
            (
                OutputTarget::File(PathBuf::from("/tmp/report.txt")),
                OutputFormat::Toml
            )
        );
        // --file without extension is rejected
        assert!(resolve_target_and_format(Some("/tmp/report"), None, None, false).is_err());
        // --directory defaults to md and rejects extensions
        assert_eq!(
            resolve_target_and_format(None, Some("/tmp/reports"), None, false).unwrap(),
            (
                OutputTarget::Directory(PathBuf::from("/tmp/reports")),
                OutputFormat::Md
            )
        );
        assert_eq!(
            resolve_target_and_format(None, Some("/tmp/reports"), Some("csv"), false).unwrap(),
            (
                OutputTarget::Directory(PathBuf::from("/tmp/reports")),
                OutputFormat::Csv
            )
        );
        assert!(resolve_target_and_format(None, Some("/tmp/reports.md"), None, false).is_err());
    }

    #[test]
    fn parse_history_limit_bounds() {
        assert!(parse_history_limit("0").is_err());
        assert!(parse_history_limit("101").is_err());
        assert!(parse_history_limit("abc").is_err());
        assert_eq!(parse_history_limit("1").unwrap(), 1);
        assert_eq!(parse_history_limit("50").unwrap(), 50);
        assert_eq!(parse_history_limit("100").unwrap(), 100);
    }

    #[test]
    fn parse_systemctl_handles_healthy_failed_and_unset_metrics() {
        let ok = sample_service_ok();
        assert!(ok.available);
        assert!(!ok.is_failed());
        assert_eq!(ok.result.as_deref(), Some("OK"));
        assert_eq!(ok.memory_bytes, Some(1_830_912));
        assert_eq!(ok.cpu_nsec, Some(9_417_000));
        assert_eq!(ok.next_run.as_deref(), Some("Tue 2026-11-24 03:00:00 CET"));

        let failed = parse_systemctl_output(
            "Result=exit-code\n\
             MemoryPeak=[not set]\n\
             CPUUsageNSec=infinity\n\
             LoadState=loaded\n\
             ActiveState=failed\n\
             SubState=failed\n",
            None,
            Some(Err("Permission denied".to_string())),
        );
        assert!(failed.is_failed());
        assert_eq!(failed.result.as_deref(), Some("FAIL"));
        assert_eq!(failed.result_reason.as_deref(), Some("exit-code"));
        assert_eq!(failed.memory_bytes, None);
        assert_eq!(failed.cpu_nsec, None);
        assert_eq!(failed.logs_error.as_deref(), Some("Permission denied"));

        let unavailable = ServiceStatus::unavailable("not installed");
        assert!(!unavailable.available);
        assert!(!unavailable.is_failed());
    }

    #[test]
    fn collect_general_and_project_status_handles_all_states_and_ignores_untracked() {
        let root = unique_temp_dir("collect");
        let tracking = root.join("repo_tracking");
        fs::create_dir_all(&tracking).unwrap();

        let now = Utc::now();
        let recent_ts = now.unix_timestamp() - 60.0;
        let stale_ts = now.unix_timestamp() - (60.0 * 60.0 * 24.0 * 45.0);

        write_tracking_xff(
            &tracking.join("passing_repo.xff"),
            true,
            recent_ts,
            "654cf9bfffceb39a09e4247576623cf5aa885a62",
            &[
                ("clippy", true, ""),
                ("build", true, ""),
                ("test", true, "ok"),
            ],
            None,
            None,
        );
        write_tracking_xff(
            &tracking.join("failing_repo.xff"),
            false,
            recent_ts,
            "5bfab3b241db377855eec58c0053596e8591289f",
            &[("test", false, "assertion failed"), ("build", true, "")],
            Some("Execution of command 'test' failed.\nassertion failed"),
            None,
        );
        write_tracking_xff(
            &tracking.join("stale_repo.xff"),
            true,
            stale_ts,
            "11111112222222",
            &[("build", true, "")],
            None,
            None,
        );
        // Untracked orphan file should be ignored by general counts
        write_tracking_xff(
            &tracking.join("orphan_repo.xff"),
            false,
            recent_ts,
            "deadbeef",
            &[],
            Some("orphan error"),
            None,
        );

        let tracked = vec![
            "passing_repo".to_string(),
            "failing_repo".to_string(),
            "stale_repo".to_string(),
            "never_repo".to_string(),
        ];
        let general = collect_general_status(
            &tracking,
            "ssh://git@serverle:2222/Xqhare/".to_string(),
            &tracked,
            sample_service_ok(),
            now,
        )
        .unwrap();

        assert_eq!(general.tracked_count, 4);
        assert_eq!(general.passing, 1);
        assert_eq!(general.failing, 1);
        assert_eq!(general.never_run, 1);
        assert_eq!(general.not_run_last_month, 1);

        // Verify canonical step ordering on passing_repo (build, test, clippy)
        let pass_proj = collect_project_status(&tracking, "passing_repo", None).unwrap();
        let step_names: Vec<&str> = pass_proj
            .latest
            .as_ref()
            .unwrap()
            .steps
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(step_names, vec!["build", "test", "clippy"]);

        // Verify failing_repo details
        let fail_proj = collect_project_status(&tracking, "failing_repo", None).unwrap();
        let fail_rec = fail_proj.latest.as_ref().unwrap();
        assert!(!fail_rec.all_succeeded);
        assert_eq!(fail_rec.short_hash(), "5bfab3b");
        assert_eq!(fail_rec.failed_steps(), vec!["test"]);
        assert!(
            fail_rec
                .primary_error()
                .unwrap()
                .contains("assertion failed")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn history_returns_newest_first_and_respects_limit() {
        let root = unique_temp_dir("history");
        let tracking = root.join("repo_tracking");
        let hist_dir = tracking.join("hades");
        fs::create_dir_all(&hist_dir).unwrap();

        let base_ts = Utc::now().unix_timestamp() - 300.0;
        write_tracking_xff(
            &hist_dir.join("2026-11-20T10-00-00Z.xff"),
            false,
            base_ts,
            "aaaaaaa",
            &[("test", false, "err1")],
            Some("err1"),
            None,
        );
        thread::sleep(Duration::from_millis(20));
        write_tracking_xff(
            &hist_dir.join("2026-11-21T10-00-00Z.xff"),
            true,
            base_ts + 100.0,
            "bbbbbbb",
            &[("test", true, "")],
            None,
            None,
        );
        thread::sleep(Duration::from_millis(20));
        write_tracking_xff(
            &hist_dir.join("2026-11-22T10-00-00Z.xff"),
            false,
            base_ts + 200.0,
            "ccccccc",
            &[("clippy", false, "warn")],
            Some("warn"),
            None,
        );

        let proj = collect_project_status(&tracking, "hades", Some(2)).unwrap();
        assert_eq!(proj.history.len(), 2);
        assert_eq!(proj.history[0].short_hash(), "ccccccc");
        assert_eq!(proj.history[1].short_hash(), "bbbbbbb");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn evaluate_health_checks_service_and_projects() {
        let passing_proj = ProjectStatus {
            name: "a".to_string(),
            latest: Some(RunRecord {
                all_succeeded: true,
                last_run_unix: None,
                last_run_rfc3339: None,
                hash: Some("1234567".to_string()),
                first_failed_command: None,
                setup_error: None,
                steps: vec![],
            }),
            history: vec![],
        };
        let failing_proj = ProjectStatus {
            name: "b".to_string(),
            latest: Some(RunRecord {
                all_succeeded: false,
                last_run_unix: None,
                last_run_rfc3339: None,
                hash: None,
                first_failed_command: Some("boom".to_string()),
                setup_error: None,
                steps: vec![],
            }),
            history: vec![],
        };
        let never_proj = ProjectStatus {
            name: "c".to_string(),
            latest: None,
            history: vec![],
        };

        let all_ok = StatusReport {
            general: None,
            projects: vec![passing_proj.clone()],
            service_for_check: sample_service_ok(),
        };
        assert!(evaluate_health(&all_ok));

        let unavail_service_ok = StatusReport {
            general: None,
            projects: vec![passing_proj.clone()],
            service_for_check: ServiceStatus::unavailable("not installed"),
        };
        assert!(evaluate_health(&unavail_service_ok));

        let failed_service = StatusReport {
            general: None,
            projects: vec![passing_proj.clone()],
            service_for_check: parse_systemctl_output(
                "Result=exit-code\nActiveState=failed\n",
                None,
                None,
            ),
        };
        assert!(!evaluate_health(&failed_service));

        let with_failing = StatusReport {
            general: None,
            projects: vec![passing_proj.clone(), failing_proj],
            service_for_check: sample_service_ok(),
        };
        assert!(!evaluate_health(&with_failing));

        let with_never = StatusReport {
            general: None,
            projects: vec![passing_proj, never_proj],
            service_for_check: sample_service_ok(),
        };
        assert!(!evaluate_health(&with_never));
    }

    fn sample_report() -> StatusReport {
        let service = sample_service_ok();
        let general = GeneralStatus {
            service: service.clone(),
            git_root: "ssh://git@serverle:2222/Xqhare/".to_string(),
            tracked_count: 2,
            passing: 1,
            failing: 1,
            never_run: 0,
            not_run_last_month: 0,
        };
        let projects = vec![
            ProjectStatus {
                name: "aequa".to_string(),
                latest: Some(RunRecord {
                    all_succeeded: true,
                    last_run_unix: Some(1_774_818_829.0),
                    last_run_rfc3339: Some("2026-03-29T21:13:49Z".to_string()),
                    hash: Some("654cf9bfffceb39a09e4247576623cf5aa885a62".to_string()),
                    first_failed_command: None,
                    setup_error: None,
                    steps: vec![StepResult {
                        name: "build".to_string(),
                        success: true,
                        output: String::new(),
                    }],
                }),
                history: vec![],
            },
            ProjectStatus {
                name: "hades".to_string(),
                latest: Some(RunRecord {
                    all_succeeded: false,
                    last_run_unix: Some(1_774_819_214.0),
                    last_run_rfc3339: Some("2026-03-29T21:20:14Z".to_string()),
                    hash: Some("5bfab3b241db377855eec58c0053596e8591289f".to_string()),
                    first_failed_command: Some(
                        "Execution of command 'test' failed.\npanic".to_string(),
                    ),
                    setup_error: None,
                    steps: vec![
                        StepResult {
                            name: "build".to_string(),
                            success: true,
                            output: String::new(),
                        },
                        StepResult {
                            name: "test".to_string(),
                            success: false,
                            output: "panic".to_string(),
                        },
                    ],
                }),
                history: vec![],
            },
        ];

        StatusReport {
            general: Some(general),
            projects,
            service_for_check: service,
        }
    }

    #[test]
    fn exports_round_trip_single_file_all_formats() {
        let root = unique_temp_dir("exports_file");
        let mut layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH);
        let thoth = Thoth::new().unwrap();
        let report = sample_report();

        let term = render_full_report_text(
            &mut layouter,
            &thoth,
            &report,
            false,
            false,
            OutputFormat::Terminal,
        );
        assert!(term.contains(BULLET));
        assert!(term.contains("Next run at: Tue 2026-11-24 03:00:00 CET"));
        assert!(term.contains("CPU time: 0.009s"));
        assert!(term.contains("Execution of command 'test' failed."));

        for fmt in [
            OutputFormat::Txt,
            OutputFormat::Md,
            OutputFormat::Json,
            OutputFormat::Toml,
            OutputFormat::Csv,
            OutputFormat::Xff,
        ] {
            let file_path = root.join(format!("single.{}", fmt.extension()));
            write_single_file(
                &file_path,
                fmt,
                &report,
                false,
                false,
                &mut layouter,
                &thoth,
            )
            .unwrap();
            assert!(file_path.is_file());

            match fmt {
                OutputFormat::Txt => {
                    let s = fs::read_to_string(&file_path).unwrap();
                    assert!(s.contains("- Last run: OK"));
                    assert!(s.contains("Project: hades"));
                }
                OutputFormat::Md => {
                    let s = fs::read_to_string(&file_path).unwrap();
                    assert!(s.contains("# Argos Status"));
                    assert!(s.contains("## hades"));
                }
                OutputFormat::Json => {
                    let parsed = mawu::read::json(&file_path).unwrap();
                    let obj = parsed.as_object().unwrap();
                    assert!(obj.get("general").is_some());
                    assert_eq!(obj.get("projects").unwrap().as_array().unwrap().len(), 2);
                }
                OutputFormat::Toml => {
                    let s = fs::read_to_string(&file_path).unwrap();
                    assert!(s.contains("[general]"));
                    assert!(s.contains("[general.service]"));
                    assert!(s.contains("[[projects]]"));
                    assert!(s.contains("name = \"hades\""));
                }
                OutputFormat::Csv => {
                    let parsed = mawu::read::csv_headed(&file_path).unwrap();
                    let rows = parsed.as_csv_object().unwrap();
                    assert_eq!(rows.len(), 2);
                }
                OutputFormat::Xff => {
                    let parsed = nabu::serde::read(&file_path).unwrap();
                    let obj = parsed.as_object().unwrap();
                    assert!(obj.get("general").is_some());
                    assert_eq!(obj.get("projects").unwrap().as_array().unwrap().len(), 2);
                }
                OutputFormat::Terminal => {}
            }
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn exports_round_trip_directory_all_formats() {
        let root = unique_temp_dir("exports_dir");
        let mut layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH);
        let thoth = Thoth::new().unwrap();
        let report = sample_report();

        for fmt in [
            OutputFormat::Txt,
            OutputFormat::Md,
            OutputFormat::Json,
            OutputFormat::Toml,
            OutputFormat::Csv,
            OutputFormat::Xff,
        ] {
            let dir_path = root.join(format!("dir_{}", fmt.extension()));
            write_directory(&dir_path, fmt, &report, false, &mut layouter, &thoth).unwrap();
            let ext = fmt.extension();
            assert!(dir_path.join(format!("general.{ext}")).is_file());
            assert!(dir_path.join(format!("aequa.{ext}")).is_file());
            assert!(dir_path.join(format!("hades.{ext}")).is_file());
        }

        let _ = fs::remove_dir_all(&root);
    }
}
