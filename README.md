# Argos

Argos is a custom home-lab CI pipeline.

It follows my "All code written by me or part of rust's standard library and libc" philosophy.
You can learn more about that [here](https://blog.xqhare.net/posts/why_solve_problems/).

For Argos to work best, one key assumption is made. Your workflow, setup and needs are the same as mine.

That being said, Argos can be used in two ways:

- On a home-lab / server
- Locally on your machine

## Assumptions

- Most (if not all) of the projects you use Argos for are interdependent.
- You use Argos for the entire depth of your code stack. (For me that means starting with `libc` and rusts standard lib up to full applications making use of most of my > 100k LoC codebase.)
- Changes to the tracked 'upstream' projects should automatically trickle down. (And you want a single place to report any problems created by accident!)

## Naming

Argos is named after the legendary faithful dog of Odysseus, who waits for his masters return to Ithaca for 20 years. Upon seing his master return home, Argos dies.

The reason is simple: Just as his namesake, Argos will be left alone, faithfully doing what it was designed to do and wait for the seldom return of its master.

Learn more about my naming scheme [here](https://blog.xqhare.net/posts/explaining_the_pantheon/).

## Prerequisites

Argos expects the following tools to be available on the host system:

- **Docker**: Used for executing all pipeline commands in isolation.
- **Git**: Used for cloning, pulling, and committing changes.
    - External hosts are technically supported.
    - Works with a local git server!
    - The user running the Argos process must have valid credentials set up for whatever git solution you have.

Additionally, ensure your host user has permissions to run Docker commands and that SSH keys are configured for Git operations if using SSH URLs.

## Roadmap

`Argos` uses my [nomos](https://github.com/xqhare/nomos) project management system.

The roadmap for this project can be found in the [nomos.nomos](./nomos.nomos) and [v1_tracking.nomos](./v1_tracking.nomos) files.

All nomos files follow the syntax defined [here](https://github.com/Xqhare/nomos/blob/master/spec/).

## Usage

After building Argos (You can figure it out, I belive in you!), move the binary into any directory of your choice.

I symlink the binary into `/user/bin/` so I can just replace the bin in my home directory with a new one; It just works™!

Argos is a CLI tool.

Run `argos -h` or `argos --help` to see detailed information on each command and its flags.

### First Run

Argos will set up automatically when first run.

Just execute the binary.

### Setting up

After the first run, update the configuration.

If you are not me (and if I were you, you would know), use `argos config --git-root ssh://a_git_url` to define your git root.

Then use `argos config --track project1 project2 …` to add projects from that git root to be tracked (and thus integrated as part of each CI run) by Argos.

Again, refer to the `argos --help` output.

#### Automatic CI Runs

Use the provided `argos.service` and `argos.timer` files to set up a periodic automatic run of the full CI pipeline.

If you don't use systemd, use something else.

## Systemd Integration

Argos provides a systemd service and timer for automated execution.

### Installation

1.  **Copy the files**:
    ```bash
    sudo cp argos.service argos.timer /etc/systemd/system/
    ```

2.  **Configure the service**:
    Edit `/etc/systemd/system/argos.service` and ensure `ExecStart` points to your `argos` binary. You should also uncomment and set `User=` and `Group=` to your local user if you are not running as root.

3.  **Enable the timer**:
    ```bash
    sudo systemctl daemon-reload
    sudo systemctl enable --now argos.timer
    ```

The default timer is set to run every day at **8:45 AM**. You can check the status and next scheduled run with:

```bash
systemctl list-timers argos.timer
```

### Per Project Configuration

Each project requires a `ArgosCI` directory in its root.

#### Basic configuration

Basic configuration is provided in a file called `argos.json` stored inside the `ArgosCI` directory. It is a simple array of commands to run:

```json
[
  "test",
  "build"
]
```

#### Advanced configuration

For more control, use `config.json` inside the `ArgosCI` directory:

```json
{
  "requires": ["nabu", "athena"],
  "test": {
    "args": ["--all-features", "--locked"],
    "requires_ext": true
  },
  "clippy": {
    "args": ["--", "-D", "warnings"]
  },
  "all": null
}
```

> [!NOTE] Because Argos is quite stupid, it will only consider a tracked project to be a dependency of another if it is declared in the project configuration file.

- **requires**: A list of repositories that must pass their CI before this repository is integrated.
- **args**: Custom arguments passed directly to the `cargo` command.
- **requires_ext**: If `true`, the command **must** find a repository-specific Dockerfile in `ArgosCI/` or it will fail. This prevents silent fallbacks to the default system Dockerfile.
- **all**: If present, runs all supported commands.

#### Argos Directory Structure Inside a Repository

The example below contains all the files Argos can read from inside a repository.

```text
[Repository Root]
└── ArgosCI/
    ├── argos.json
    ├── config.json
    ├── Dockerfile
    └── {command}/
        └── Dockerfile
```

#### Supported Commands

- `test` - Runs `cargo test`
- `examples-test` - Runs `cargo test --examples`
- `build` - Runs `cargo build`
- `doc` - Runs `cargo doc --no-deps`
- `doc-test` - Runs `cargo test --doc`
- `clippy` - Runs `cargo clippy --fix`. Note: This command always enforces `clippy::all` and `clippy::pedantic` lints.
- `format` - Runs `cargo fmt`
- `update` - Runs `cargo update`
- `license` (**Local**): Updates MIT license years based on git history. Supports files called `LICENSE` and `LICENSE-MIT`. Only works with MIT licenses.

> [!NOTE] **`clippy`, `format`, `license` and `update`**: These commands are run after the test pipeline. Changes are only committed and pushed if the tests pass after the modification.

## Docker Integration

Argos uses Docker to provide an isolated and consistent environment for all Cargo commands. 

### How it works

Every command (except `license`) is executed within an ephemeral Docker container (`docker run --rm`). 

1.  **Shared Cache**: Argos maintains a shared Cargo cache directory on the host (`{dataDirectory}/argos/cargo_cache`) which is mounted into every container. This prevents redundant crate downloads.
2.  **User Mapping**: Argos automatically detects your host User ID and Group ID and maps them into the container. This ensures that any files created (like `target/` or `Cargo.lock` updates) are owned by you on the host.
3.  **Automatic Build**: Before running a command, Argos builds the required Docker image to ensure it is up-to-date.

### Dockerfile Hierarchy

Argos searches for Dockerfiles in the following order:

1.  **Command Specific**: `ArgosCI/{command}/Dockerfile` (e.g., `ArgosCI/test/Dockerfile`)
2.  **Repository Wide**: `ArgosCI/Dockerfile`
3.  **System Fallback**: `{dataDirectory}/argos/Dockerfile.default`

Argos automatically creates a `Dockerfile.default` based on `rust:latest` if it doesn't exist. You can find a template in the root of the Argos repository named `sample.Dockerfile`.

## Automatic Cleanup

To prevent disk space exhaustion, Argos automatically runs `cargo clean` inside the Docker container for a repository if:
- Any command in the integration pipeline fails.
- The `target/` directory for that repository exceeds **2 GB**.


## Process Prioritization

To ensure that Argos does not interfere with the responsiveness of your home-lab or development environment, Argos can be configured to run with **Idle** priority:

`argos run --idle`

## Internal Design

### Argos Directory Structure

```text
[Data Directory] (usually ~/.local/share)
└── argos/
    ├── repo_list.json
    ├── Dockerfile.default
    ├── cargo_cache/
    ├── repo_tracking/
    │   ├── {repo}.json
    │   ├── {repo}.xff
    │   └── {repo}/
    │       └── {dateTime}.xff
    └── {repo}/ (Cloned repositories)
        └── ArgosCI/
            ├── argos.json
            ├── config.json
            └── Dockerfile
```

### Output

The output for the latest run of each repository is saved in:

- **JSON Report:** `{dataDirectory}/argos/repo_tracking/{repo}.json`
- **XFF Data:** `{dataDirectory}/argos/repo_tracking/{repo}.xff`

Historical data for the last 100 runs is maintained in:
`{dataDirectory}/argos/repo_tracking/{repo}/{dateTime}.xff`

---

For more information on the start of Argos, see the [histroical startup notes](historical-startup-notes.md).
