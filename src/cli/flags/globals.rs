use athena::text_layouter::TextLayouter;
use eshu::{Cli, CliFlag, Store, StoreSyntax, StoreType};
use mawu::XffValue;
use nabu::{Array, xff};
use thoth::Thoth;

use crate::{cli::eprint_and_exit, env::Environment, read_repo_list};

pub fn global_flags(layouter: &mut TextLayouter, thoth: &Thoth) -> Vec<CliFlag> {
    let prj_long_abt = {
        layouter.clear();
        layouter
            .line("Using the '--project' flag is safe in all circumstances.")
            .blank_line();
        layouter
            .line("Passing this flag into 'argos' itself (e.g. 'argos -p ProjectName') is ignored.")
            .blank_line();
        layouter
            .line("Subcommand specific behaviour:")
            .indented(|ind| {
                ind.list(|list| {
                    list.list_member(
                        "'run': Runs the passed in projects through their configured CI pipeline.",
                    )
                    .list_member("'clean': Cleans data impacting the passed in projects.")
                    .list_member("'status': Prints status information for the passed in projects.")
                    .list_member(
                        "'config': Ignores passed in projects via --project. Use 'config --track Project' instead.",
                    )
                    .list_member("'deps': Shows dependency status for passed in projects only.")
                    .list_member("'logs': Ignores passed in projects.");
                });
            })
            .blank_line()
            .line("Passing in several projects can be done one of two ways:")
            .list(|list| {
                list.list_member("'argos -p Project1 -p Project2'")
                    .list_member("'argos -p Project1 Project2'");
            });
        layouter.render(thoth).expect("Must be valid")
    };
    vec![
        CliFlag::new("project")
            .with_flag_char('p')
            .with_short_about("Limit the execution to a single, or many specific projects.")
            .with_long_about(&prj_long_abt)
            .with_required_store(StoreType::Value, StoreSyntax::Detached)
            .build()
            .expect("Must be valid"),
    ]
}

pub fn get_projects(cli: &Cli, env: &mut Environment) -> Array {
    if let Some(store) = cli.get_flag_store("project") {
        match store {
            Store::Value(ary) => {
                let mut out = Array::with_capacity(ary.len());
                let tracked_repos = match read_repo_list(env) {
                    Ok(repos) => repos,
                    Err(err) => {
                        eprint_and_exit(
                            format!("Unable to construct the repo list.\n\nError: {err}"),
                            env,
                        );
                        unreachable!("above fn exits")
                    }
                };
                for entry in ary {
                    let entry = xff!(entry);
                    if tracked_repos.contains(&entry) {
                        out.push(entry);
                    } else {
                        eprint_and_exit(
                            format!(
                                "Supplied project '{entry}' not a tracked project.\n\nUse 'argos config --track {entry}' to track the project."
                            ),
                            env,
                        );
                    }
                }
                out
            }
            _ => {
                unreachable!(
                    "Eshu ensures that the return cannot be `KeyValue` (`StoreType::Value`) or `Exists` (store is required)"
                )
            }
        }
    } else {
        Array::new()
    }
}

#[test]
fn global_flags_construction() {
    let mut layouter = TextLayouter::new(32);
    let thoth = Thoth::new().unwrap();
    global_flags(&mut layouter, &thoth);
}
