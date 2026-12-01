use std::{
    fs::{self, File, remove_dir_all},
    io::stdin,
    path::PathBuf,
    process::exit,
};

use athena::text_layouter::{TextLayouter, bullet_chars::unicode::TRIANGULAR_BULLET};
use eshu::{CliCommand, CliFlag, MAX_HELP_TEXT_WIDTH};
use nabu::Array;
use thoth::Thoth;

use crate::{
    cli::{flags::clean_flags, get_repo_list_or_projects},
    env::{Environment, RepoEnvironment},
    error::{
        ArgosError, ArgosResult,
        exit_codes::{EXIT_ERR, EXIT_USAGE},
    },
    remove_lockfile,
};

struct CleanFlags {
    pub(crate) repos: bool,
    pub(crate) repo_target: bool,
    pub(crate) shared_cache: bool,
    pub(crate) history: bool,
    pub(crate) tracking: bool,
    pub(crate) purge: bool,
    pub(crate) purge_all: bool,
}

impl CleanFlags {
    pub fn new<'c>(cli: &eshu::Cli<'c>) -> CleanFlags {
        let repos = cli.is_flag_entered("repos");
        let repo_target = cli.is_flag_entered("repo-target");
        let shared_cache = cli.is_flag_entered("shared-cache");
        let history = cli.is_flag_entered("history");
        let tracking = cli.is_flag_entered("tracking");
        let purge = cli.is_flag_entered("purge");
        let purge_all = cli.is_flag_entered("purge-all");
        CleanFlags {
            repos,
            repo_target,
            shared_cache,
            history,
            tracking,
            purge,
            purge_all,
        }
    }
    pub fn any_active(&self) -> bool {
        if self.repos
            || self.shared_cache
            || self.history
            || self.tracking
            || self.purge
            || self.purge_all
        {
            true
        } else {
            false
        }
    }
    pub fn all_inactive(&self) -> bool {
        !self.any_active()
    }
}

pub fn cli_clean<'c>(cli: &eshu::Cli<'c>, env: &mut Environment) {
    let projects = get_repo_list_or_projects(cli, env);
    let clean_flags = CleanFlags::new(cli);
    let dry_run = cli.is_flag_entered("dry-run");
    let yes_overwrite = cli.is_flag_entered("yes");
    if clean_flags.all_inactive() {
        println!();
        println!(
            "The clean subcommand requires the use of at least one flag to specify what data to delete."
        );
        println!();
        cli.print_help();
        return;
    }
    let (mut dry, do_dry) = {
        if dry_run {
            (Vec::<String>::with_capacity(128), true)
        } else {
            (Vec::with_capacity(0), false)
        }
    };
    let list = match gather_project_files(&projects, env) {
        Ok(files) => match make_deletion_list(env, &files, &clean_flags) {
            Ok(list) => list,
            Err(err) => {
                eprint_and_exit(
                    format!("Cannot gather needed project files.\nError: '{err:#?}'"),
                    env,
                );
                unreachable!("Previous fn exits")
            }
        },
        Err(err) => {
            eprint_and_exit(
                format!("Cannot gather needed project files.\nError: '{err:#?}'"),
                env,
            );
            unreachable!("Previous fn exits")
        }
    };
    let del_rep = build_deletion_report(&list, &mut env.layouter, &env.thoth);
    if do_dry {
        dry.push(del_rep);
        dry.push(
            "> Argos would now ask for user confirmation (if the --yes flag was not used)."
                .to_string(),
        );
        dry.push("> Argos would then delete all files listed.".to_string());
    } else {
        println!("{del_rep}");
    }
    if !dry_run && !yes_overwrite {
        if !get_user_confirmation() {
            return;
        }
    }
    if !do_dry {
        for project in list {
            for file in &project.1 {
                let fd = match File::open(file.0.clone()) {
                    Ok(fd) => fd,
                    Err(err) => {
                        eprint_and_exit(format!("Cannot get file handle.\nError: '{err:#?}'"), env);
                        unreachable!("Previous fn exits")
                    }
                };
                let meta = match fd.metadata() {
                    Ok(meta) => meta,
                    Err(err) => {
                        eprint_and_exit(format!("Cannot get file handle.\nError: '{err:#?}'"), env);
                        unreachable!("Previous fn exits")
                    }
                };
                if meta.is_dir() {
                    if let Err(err) = remove_dir_all(file.0.clone()) {
                        eprint_and_exit(
                            format!(
                                "Cannot delete directory '{:#?}'.\nError: '{err:#?}'",
                                file.0
                            ),
                            env,
                        );
                    }
                } else if meta.is_file() {
                    if let Err(err) = remove_dir_all(file.0.clone()) {
                        eprint_and_exit(
                            format!("Cannot delete file '{:#?}'.\nError: '{err:#?}'", file.0),
                            env,
                        );
                    }
                }
            }
        }
    } else {
        let mut dry_run_layouter = TextLayouter::new(MAX_HELP_TEXT_WIDTH - 1);
        dry_run_layouter.reserve(dry.len() + 5);
        dry_run_layouter
            .line("Argos is doing a 'dry-run'. No changes will be made.")
            .blank_line()
            .line("Actions Argos *would* have taken are prepended with a '>'.")
            .line("E.g. '> Argos would now clean …'.")
            .blank_line();
        for entry in dry {
            dry_run_layouter.line(entry);
        }
        let text = dry_run_layouter.render(&env.thoth).expect("Invalid utf");
        println!("{text}");
    }
}

fn eprint_and_exit(msg: String, env: &Environment) {
    eprintln!("{msg}");
    let _ = remove_lockfile(&env.lockfile);
    exit(EXIT_ERR)
}

fn build_deletion_report(
    del_list: &Vec<(String, Vec<(PathBuf, String, u64)>)>,
    layouter: &mut TextLayouter,
    thoth: &Thoth,
) -> String {
    layouter.clear();
    layouter.line("Impacted files:");
    let mut total = 0u64;
    layouter.list(|list| {
        for entry in del_list {
            list.list_member(entry.0.clone()).sublist(|sub| {
                sub.set_symbol(TRIANGULAR_BULLET);
                let mut sub_total = 0u64;
                for file in &entry.1 {
                    sub.list_member(format!("'{:#?}' with size: '{}'", file.0, file.1));
                    sub_total += file.2;
                }
                sub.list_member(format!("Total size: {}", cast_size_in_bytes_up(sub_total)));
                total += sub_total;
            });
        }
    });
    layouter.line(format!(
        "Will free {} of space.",
        cast_size_in_bytes_up(total)
    ));
    layouter.render(thoth).expect("Invalid utf")
}

/// Returns `Vec<(Source/Owner, Vec<(FilePath, FileSize)>)>`
///
/// The FileSize is transformed to an appropriate scale for display.
fn make_deletion_list(
    env: &Environment,
    project_files: &Vec<RepoEnvironment>,
    clean_flags: &CleanFlags,
) -> ArgosResult<Vec<(String, Vec<(PathBuf, String, u64)>)>> {
    fn make_deletion_entry(path: PathBuf) -> ArgosResult<(PathBuf, String, u64)> {
        let file_size = File::open(&path)
            .map_err(|e| ArgosError::Clean(e.to_string()))?
            .metadata()
            .map_err(|e| ArgosError::Clean(e.to_string()))?
            .len();
        Ok((path, cast_size_in_bytes_up(file_size), file_size))
    }
    const ARGOS_INTERNAL: &str = "Argos internal storage";
    let mut out: Vec<(String, Vec<(PathBuf, String, u64)>)> =
        Vec::with_capacity(project_files.len());
    if clean_flags.shared_cache || clean_flags.purge || clean_flags.purge_all {
        out.push((
            ARGOS_INTERNAL.to_string(),
            vec![make_deletion_entry(env.argos_cargo_cache_path.clone())?],
        ));
    }
    if (clean_flags.history || clean_flags.purge || clean_flags.purge_all) && !clean_flags.tracking
    {
        let mut paths = Vec::new(); // Consider starting cap of total tracked project amount
        let tracking_dir = fs::read_dir(&env.argos_repo_tracking_path)
            .map_err(|e| ArgosError::Clean(e.to_string()))?;
        for entry in tracking_dir {
            if let Ok(entry) = entry {
                let meta = entry
                    .metadata()
                    .map_err(|e| ArgosError::Clean(e.to_string()))?;
                if meta.is_dir() {
                    paths.push((entry.path(), cast_size_in_bytes_up(meta.len()), meta.len()));
                }
            }
        }
        out.push((ARGOS_INTERNAL.to_string(), paths));
    }
    if clean_flags.tracking || clean_flags.purge || clean_flags.purge_all {
        out.push((
            ARGOS_INTERNAL.to_string(),
            vec![make_deletion_entry(env.argos_repo_tracking_path.clone())?],
        ));
    }
    for project in project_files {
        let path = if clean_flags.repos || clean_flags.purge || clean_flags.purge_all {
            project.repo_path.clone()
        } else if clean_flags.repo_target {
            project.repo_path.join("target")
        } else {
            eprintln!(
                "To clean specific project files, you need to pass in '--repos' or '--repo-target' for argos to know what to delete."
            );
            let _ = remove_lockfile(&env.lockfile);
            exit(EXIT_USAGE)
        };
        out.push((project.repo.clone(), vec![make_deletion_entry(path)?]));
    }
    if clean_flags.purge_all {
        let mut tmp = Vec::new();
        tmp.push(make_deletion_entry(env.repo_list_path.clone())?);
        tmp.push(make_deletion_entry(env.argos_repo_tracking_path.clone())?);
        tmp.push(make_deletion_entry(env.default_dockerfile_path.clone())?);
        out.push((ARGOS_INTERNAL.to_string(), tmp));
    }
    Ok(out)
}

/// Takes a byte_size and transforms it into an appropriate scale for display.
fn cast_size_in_bytes_up(byte_size: u64) -> String {
    const KB: u64 = 1000;
    const MB: u64 = KB * 1000;
    const GB: u64 = MB * 1000;
    if byte_size < KB {
        format!("{byte_size} Bytes")
    } else if byte_size < MB {
        let byte_size = (byte_size as f64) / (KB as f64);
        format!("{byte_size:.1} Kilobytes")
    } else if byte_size < GB {
        let byte_size = (byte_size as f64) / (MB as f64);
        format!("{byte_size:.1} Megabytes")
    } else {
        let byte_size = (byte_size as f64) / (GB as f64);
        format!("{byte_size:.1} Gigabytes")
    }
}

fn gather_project_files(repos: &Array, env: &Environment) -> ArgosResult<Vec<RepoEnvironment>> {
    let mut out = Vec::with_capacity(repos.len());
    for repo in repos {
        out.push(RepoEnvironment::new(&repo.to_string(), env)?)
    }
    Ok(out)
}

fn get_user_confirmation() -> bool {
    let mut s = String::new();
    println!(
        "You are about to delete files permanently. There is no built-in way of recovering these files. Are you sure? Type 'Yes. Delete my files!' to confirm. "
    );
    stdin()
        .read_line(&mut s)
        .expect("Did not enter a valid string");
    let s = s.trim();
    if s == "Yes. Delete my files!" {
        true
    } else {
        println!("Aborting.");
        println!("'{s}' does not match 'Yes. Delete my files!'.");
        println!("No files were deleted.");
        false
    }
}

pub struct Clean {
    about: String,
    flags: Vec<CliFlag>,
}
impl Clean {
    pub fn new(env: &mut Environment) -> Clean {
        let about = {
            env.layouter.clear();
            env.layouter
                .line("Used to free up disk space.")
                .blank_line()
                .line("Argos limits the space that it uses by itself.")
                .line("Calling this during normal usage is not necessary.")
                .blank_line()
                .line("This is most useful when dealing with flaky repos or if you need to clean up failed runs manually.")
                .blank_line()
                .line("Please note this will delete data without any in-built way of recovering that data.")
                .render(&env.thoth)
                .expect("Invalid utf")
        };
        Clean {
            about,
            flags: clean_flags(&mut env.layouter, &env.thoth),
        }
    }
}
impl<'c> CliCommand<'c> for Clean {
    fn name(&self) -> String {
        "clean".to_string()
    }
    fn short_about(&self) -> String {
        "Remove data from disk.".to_string()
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
