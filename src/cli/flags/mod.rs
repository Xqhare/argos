use athena::text_layouter::TextLayouter;
use eshu::{CliFlag, StoreSyntax, StoreType};
use thoth::Thoth;

pub mod globals;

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
}
