# Development Guide

Everything needed to build, run, test, debug, and maintain USB Duplicator. For versioning and publishing releases, see [RELEASING.md](RELEASING.md).

## Prerequisites

1. You need to be running Windows 11 or later.
2. Install Rust and the Visual Studio Build Tools (MSVC and the Windows SDK):
   ```sh
   winget install --id Rustlang.Rustup --source winget --exact --accept-source-agreements --accept-package-agreements
   winget install --id Microsoft.VisualStudio.BuildTools --source winget --exact --force --accept-source-agreements --accept-package-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.28000"
   ```
3. Open a new terminal so it finds `cargo`.
4. Install the test, coverage, and security tools once:
   ```sh
   rustup component add llvm-tools
   cargo install --locked cargo-nextest cargo-llvm-cov cargo-deny
   ```

## Building and Running

| Goal | Command | Output / Notes |
| --- | --- | --- |
| Quick compile check (fastest) | `cargo check` | Checks for errors without producing an `.exe` |
| Build and launch (debug) | `cargo run` | Fast unoptimized build; launches the app |
| Build debug `.exe` only | `cargo build` | Outputs `target\debug\usb-duplicator.exe` |
| Build standalone release `.exe` | `cargo build --release --locked` | Outputs `target\release\usb-duplicator.exe`, which runs on its own without any other files |
| Build and launch (release) | `cargo run --release --locked` | Builds and launches the release `.exe` |

`--locked` tells Cargo to use the exact dependency versions in `Cargo.lock` without modifying it.

## Checks Before Every Commit

Pull requests run these same checks (see [GitHub Workflows](#github-workflows)):

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo coverage
cargo deny check
```

To auto-format all Rust files, run `cargo fmt`.

`cargo coverage` runs all automated tests and fails if they cover less than 70% of the lines in `src`. Windows open and close by themselves for about 30 seconds while it runs. For a quick check without windows, use `cargo test --locked`.

## Testing and Coverage

| Tests | Location | Command |
| --- | --- | --- |
| **All automated tests** (excludes `command_windows_stay_open`) | `tests\` | `cargo nextest run --locked --run-ignored all` (or `cargo coverage` with coverage) |
| **Single functions**, with fixed examples | `tests\unit\*.rs` | `cargo test --locked` |
| **One specific test or module** | `tests\unit\*.rs` | `cargo test --locked <name>` (e.g. `percent_signs_are_escaped` or `drives`) |
| **Safety rules**, with thousands of random paths, drives and options | `tests\unit\script_random.rs` | `cargo test --locked script_random` |
| **Generated scripts**, executed in Command Prompt | `tests\unit\script.rs` | `cargo test --locked -- --ignored script_runs` |
| **Instant runs**: two scripts in real Command Prompt windows, which close by themselves | `tests\unit\files.rs` | `cargo test --locked -- --ignored second_run` |
| **The real application**: clicks its buttons, reads what it shows, and executes a saved script | `tests\app.rs` | `cargo nextest run --run-ignored all -E "binary(app)"` |
| **Command Prompt windows** stay open. Close them by hand. | `tests\unit\files.rs` | `cargo test -- --ignored command_windows` |

No test touches a real drive. Scripts only run on temporary drive letters that point to temporary folders, and commands that clear drives are replaced. The application tests cancel every question about running a script or about the `C:` drive.

> [!NOTE]
> Avoid running `cargo test -- --ignored` without a filter: it includes `command_windows_stay_open`, which opens real Command Prompt windows that must be closed by hand. `cargo nextest` and `cargo coverage` leave it out automatically.

To inspect line-by-line coverage in your browser, run:

```sh
cargo coverage
cargo coverage-report --html --open
```

## Debugging in VS Code

`rust-analyzer` does not add a top-bar Play button, but it provides inline **CodeLens** actions:

- Open `src/main.rs` — clickable **`Run | Debug`** links appear directly above `fn main()`.
- Open any test file under `tests/` — clickable **`Run Test | Debug`** links appear above each `#[test]` / `#[rstest]`.
- You can also run **`rust-analyzer: Run`** or **`rust-analyzer: Debug`** from the Command Palette (`Ctrl+Shift+P`).

To hit breakpoints when clicking **Debug**, install the **CodeLLDB** (`vadimcn.vscode-lldb`) extension (or Microsoft's **C/C++** extension).

Because `src/main.rs` sets `#![windows_subsystem = "windows"]` so no black console window opens behind the GUI, `println!` does not appear when running the `.exe`. For runtime diagnostics, use `tracing::debug!` / `info!` / `error!` and check the log file in `target\debug\logs\`. Inside tests, `println!` appears on failure or when passing `-- --nocapture`.

## GitHub Workflows

GitHub Actions runs these workflows from `.github\workflows`:

| Workflow | Runs on | Role |
| --- | --- | --- |
| **Checks** (`checks.yml`) | Pull requests into `dev` or `main` | Checks that the code is formatted, passes the linter and works. Fails if the tests cover less than 70% of the lines in `src`. |
| **Security** (`security.yml`) | Pull requests into `dev` or `main`, every Monday, or started by hand | Uses `cargo-deny` to check the dependencies for known vulnerabilities, unmaintained or unsound packages, and unexpected licenses or sources. Settings are in `deny.toml`. |
| **CodeQL** (`codeql.yml`) | Pull requests into `dev` or `main`, pushes to these branches, and every Monday | Scans the Rust code and the workflows themselves for risky patterns. |
| **Release** (`release.yml`) | Pushing a `v*` tag | Checks the tag against `Cargo.toml` and `CHANGELOG.md`, builds the `.exe`, and creates a draft release. A person publishes it, see [RELEASING.md](RELEASING.md). |

Security and CodeQL also run every week because new vulnerabilities and better rules can turn up problems in code that did not change.

Where to find the results:

- **Checks:** The run's summary page shows the coverage table. The `test-reports` artifact contains the test results and the line-by-line HTML coverage report.
- **CodeQL:** The **Security** tab on GitHub.
- **Release:** The draft on the **Releases** page.

To run Checks and Security locally, use the commands in [Checks Before Every Commit](#checks-before-every-commit). CodeQL only runs on GitHub.

**Dependabot** is not a workflow, but works alongside them. Every week, it opens pull requests into `dev` for new versions of the dependencies and of the actions in the workflows. It skips routine updates of `winsafe`, which is pinned on purpose, but still allows security updates. Settings are in `.github\dependabot.yml`.

## Project Files

| Path | Contents |
| --- | --- |
| `src\main.rs` | Binary entry point (`#![windows_subsystem = "windows"]`) |
| `src\lib.rs` | Internal library crate exposing modules for the binary and tests |
| `src\drives.rs` | Drive letter parsing and safety checks |
| `src\source` | Source path checks. `aliases.rs` finds out whether the source is on a destination drive under another name, `windows.rs` asks Windows for the names. |
| `src\script.rs` | Script generation |
| `src\files.rs` | Saving and running scripts |
| `src\logging.rs` | Log files |
| `src\messages.rs` | Message box texts |
| `src\ui` | Windows, controls and dialogs. `main_window.rs` connects them to the logic, `panes.rs` contains the three ways to choose the drives. |
| `assets` | App icon and the images shown in the app |
| `build.rs` | Icon, version information and manifest |
| `tests` | All tests: `tests\unit` for unit, random and script tests; `tests\app.rs` for real-app tests; `tests\support` for helpers |
| `.cargo\config.toml` | The `cargo coverage` and `cargo coverage-report` aliases |
| `.config\nextest.toml` | Test runner settings and concurrency groups |
| `deny.toml` | Dependency scan settings |
| `.github\workflows` | Automatic checks, scans and releases, see [GitHub Workflows](#github-workflows) |
| `.github\dependabot.yml` | Automatic dependency update settings |
| `Cargo.toml` | App version, dependencies and build settings |
| `Cargo.lock` | Exact dependency versions |
| `README.md` | Introduction for users |
| `CHANGELOG.md` | Changes in each version. The release notes are taken from it. |
| `AGENTS.md` | Instructions and safety rules for AI coding agents |
| `RELEASING.md` | Versioning, changelog, tagging and release process |
