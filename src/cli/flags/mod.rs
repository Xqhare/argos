use athena::text_layouter::TextLayouter;
use eshu::{CliFlag, StoreSyntax, StoreType};
use thoth::Thoth;

pub mod globals;
pub fn status_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let mut out: Vec<CliFlag> = Vec::with_capacity(8);
    let file_about = {
        layouter.clear();
        layouter
            .line("Cannot be used together with `--directory`.")
            .line("Filetype detection by passed in file extension. You can overwrite it with '--format'.")
            .line("The passed in path has to be a valid filepath with an extension. If the file exists, it will be overwritten.")
            .blank_line()
            .header("Supported filetypes:")
            .list(|list| {
                list.list_member(".txt")
                    .list_member(".md")
                    .list_member(".toml")
                    .list_member(".json")
                    .list_member(".csv")
                    .list_member(".xff");
            })
            .render(thoth)
            .expect("Invalid utf")
    };
    let dir_about = {
        layouter.clear();
        layouter
            .line("Cannot be used together with `--file`.")
            .line("Defaults to generating '.md' files. You can overwrite it with '--format'.")
            .line("The passed in path has to be a valid path without an extension. If the directory exists, the generated files will be placed inside.")
            .render(thoth)
            .expect("Invalid utf")
    };
    let fmt_about = {
        layouter.clear();
        layouter
            .header("Supported filetypes:")
            .list(|list| {
                list.list_member(".txt: '--format txt'")
                    .list_member(".md: '--format md'")
                    .list_member(".toml: '--format toml'")
                    .list_member(".json: '--format json'")
                    .list_member(".csv: '--format csv'")
                    .list_member(".xff: '--format xff'");
            })
            .render(thoth)
            .expect("Invalid utf")
    };
    let his_about = {
        layouter.clear();
        layouter
            .line("By default 'status' only shows the most recent run of any project.")
            .line("You can show up to the last 100 runs of any project (if it was run for long enough to accumulate 100 runs of course).")
            .line("Consider using '--project' to limit the output.")
            .render(thoth)
            .expect("Invalid utf")
    };
    out.push(
        CliFlag::new("failing")
            .with_flag_char('f')
            .with_short_about(
                "Limits output to status information for projects with failing integration runs.",
            )
            .with_long_about(
                "Shows the general status summary followed by detailed failure output for projects whose most recent CI run failed.",
            )
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("file")
            .with_short_about("Record all output into a single file.")
            .with_long_about(file_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("directory")
            .with_short_about("All output is recorded into a single directory.")
            .with_long_about(dir_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("full")
            .with_short_about("Adds status output for each project.")
            .with_long_about("Irrelevant if using '--history', '--failing' or '--check'.")
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("format")
            .with_flag_char('F')
            .with_short_about("Overwrite the file format for both `--file` and `--directory`.")
            .with_long_about(fmt_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("history")
            .with_short_about("Show a timeline of past runs.")
            .with_long_about(his_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("check")
            .with_flag_char('c')
            .with_short_about(
                "Exits 0 if all tracked repos pass (and service isn't failed), 1 otherwise.",
            )
            .with_long_about(
                "Useful for querying argos for health checks, system monitors or similar.",
            )
            .build()
            .expect("Invalid construction"),
    );
    out
}
pub fn logs_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let mut out: Vec<CliFlag> = Vec::with_capacity(8);
    let missing_about = {
        layouter.clear();
        layouter
            .line("Limits the output to the set amount of lines.")
            .line("Values must be numeric and bigger than 0.")
            .render(thoth)
            .expect("Invalid utf")
    };
    out.push(
        CliFlag::new("line-number")
            .with_flag_char('n')
            .with_short_about("Limit the amount of logs that are displayed.")
            .with_long_about(missing_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out
}
pub fn deps_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let mut out: Vec<CliFlag> = Vec::with_capacity(8);
    let missing_about = {
        layouter.clear();
        layouter
            .line("Limits the output to only contain dependencies not currently tracked by Argos.")
            .blank_line()
            .line("Can be used together with '--project Project1' to limit the output further.");
        layouter.render(thoth).expect("Invalid utf")
    };
    out.push(
        CliFlag::new("missing")
            .with_short_about("Print dependencies not tracked by argos.")
            .with_long_about(missing_about)
            .build()
            .expect("Invalid construction"),
    );
    out
}
pub fn config_flags() -> Vec<CliFlag> {
    let mut out: Vec<CliFlag> = Vec::with_capacity(8);
    out.push(
        CliFlag::new("track")
            .with_short_about("Add project[s] to the tracker.")
            .with_long_about(
                "This adds the specified project[s] to be integrated when using 'argos run'.\n\nYou can use 'argos config --track Project1 Project2' to track several projects at once.",
            )
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("untrack")
            .with_short_about("Remove project[s] to the tracker.")
            .with_long_about(
                "By removing the project[s] from the tracker, you do not delete the already cached data for them.\nTo remove that data, refer to the 'clean' subcommand.\n\nYou can use 'argos config --untrack Project1 Project2' to untrack several projects at once.",
            )
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("git-root")
            .with_short_about("Update the git-root.")
            .with_long_about("A must use for anyone who isn't me (as the hard coded default is my personal git server.).\n\nSupported formats:\n- ssh://\n- https://\n- http://\n- user@host:\n\n")
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid construction"),
    );
    out
}
pub fn clean_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let mut out: Vec<CliFlag> = Vec::with_capacity(8);
    out.push(
        CliFlag::new("yes")
            .with_flag_char('y')
            .with_short_about("Skips the confirmation dialogue for file deletions.")
            .with_long_about("This is useful to force argos to delete. Use with extreme care.")
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("repos")
            .with_short_about("Clears all cloned repositories and their contained 'target/'")
            .with_long_about(
                "This is useful to force argos to freshly clone every tracked project.",
            )
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("repo-target")
            .with_short_about("Clears the 'target/' directory of all cloned repositories")
            .with_long_about("This clears build and doc artifacts generated by 'cargo'.")
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("shared-cache")
            .with_short_about("Clears the shared 'cargo_cache/'.")
            .with_long_about("This cache stores common dependencies of the tracked projects to minimise integration runs.\nClearing it forces argos to build all projects again.")
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("history")
            .with_short_about("Clears the 'repo_tracking/' sub directories.")
            .with_long_about("This clears all previous run history.")
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("tracking")
            .with_short_about("Clears all data from 'repo_tracking/'.")
            .with_long_about(
                "Useful if you desire to clean everything that has happend in any previous run.",
            )
            .build()
            .expect("Invalid construction"),
    );
    let purge_about = {
        layouter.clear();
        layouter
            .line("This clears all data with the exception of:")
            .list(|list| {
                list.list_member("'repo_list.json' => Project tracking & git root.")
                    .list_member("'Dockerfile.default' => The default Dockerfile")
                    .list_member("'repo_tracking/' => History of previous runs");
            })
            .render(thoth)
            .expect("Invalid utf")
    };
    out.push(
        CliFlag::new("purge")
            .with_short_about("Deletes everything not required for argos to function.")
            .with_long_about(purge_about)
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("purge-all")
            .with_short_about("Deletes all data.")
            .with_long_about(
                "Please take extreme care. Nothing of argos's data will be left afterwards.\n\nUseful for uninstalling argos.",
            )
            .build()
            .expect("Invalid construction"),
    );
    out.push(
        CliFlag::new("dry-run")
            .with_short_about("Does a dry run of the clean command.")
            .with_long_about("Lists exactly which directories/images would be removed and how much disk space would be reclaimed before deleting anything.")
            .build()
            .expect("Invalid construction"),
    );
    out
}
pub fn run_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let mut out = Vec::with_capacity(8);
    out.push(
        CliFlag::new("idle")
            .with_short_about("Sets the scheduler and the IO nice value to 'IDLE'")
            .with_long_about("This tells the OS that the argo process should only be executed when both the CPU and IO handler are idle.\nPut another way, any other process requesting system ressources should be prioritised over argos.\nThis is useful for runs executed on a set schedule, e.g. with the 'argos.service' for systemctl invokations.")
            .build().expect("Invalid Flag construction"));
    out.push(
        CliFlag::new("skip-unchanged")
            .with_short_about("Skip any project with previously passing CI, if the git hash stayed the same.")
            .with_long_about("This is useful for runs executed on a set schedule, e.g. with the 'argos.service' for systemctl invokations.")
            .build().expect("Invalid Flag construction"));
    out.push(
        CliFlag::new("dry-run")
        .with_short_about("Verify the configuration of argos and any tracked project.\nPrints any actions in the order they would have been taken, without actually doing anything.")
        .with_long_about("Loads repo_list.json, computes the Kahn dependency order, evaluates --skip-unchanged (hashes + periodic timer), and prints what would run / what would be skipped and why. No pulling, pushing or building docker images.\nGreat for verifying requires ordering and debugging skip logic safely.")
            .build().expect("Invalid Flag construction"));
    out.push(
        CliFlag::new("no-commit")
        .with_short_about("Runs the full pipeline locally without committing or pushing (but still executing) clippy, format, update, or license changes.")
        .with_long_about("Useful for validating configurations or debugging flaky projects.")
            .build().expect("Invalid Flag construction"));
    let steps_long_about = {
        layouter.clear();
        let tmp = layouter
            .line("Available steps:")
            .indented(|ind| {
                ind.list(|list| {
                    list.list_member("all")
                        .list_member("build")
                        .list_member("test")
                        .list_member("examples-test")
                        .list_member("doc")
                        .list_member("doc-test")
                        .list_member("clippy")
                        .list_member("format")
                        .list_member("update")
                        .list_member("license");
                });
            })
            .blank_line()
            .line("To execute several, use: 'argos run --steps build test doc'")
            .render(thoth);
        tmp.expect("Invalid Flag construction")
    };
    out.push(
        CliFlag::new("steps")
            .with_short_about("Run the specified integration steps.")
            .with_long_about(&steps_long_about)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Invalid Flag construction"),
    );
    out
}
#[test]
fn run_flags_construction() {
    let mut layouter = TextLayouter::new(32);
    let thoth = Thoth::new().unwrap();
    run_flags(&mut layouter, &thoth);
    clean_flags(&mut layouter, &thoth);
    status_flags(&mut layouter, &thoth);
}
