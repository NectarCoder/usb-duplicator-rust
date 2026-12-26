# Development Guide

Everything needed to build, run, test, debug, and maintain USB Duplicator. For versioning and publishing releases, see [RELEASING.md](RELEASING.md).

## Prerequisites

1. Install Rust and the Visual Studio Build Tools (MSVC and the Windows SDK):
   ```sh
   winget install --id Rustlang.Rustup --source winget --exact --accept-source-agreements --accept-package-agreements
   winget install --id Microsoft.VisualStudio.BuildTools --source winget --exact --force --accept-source-agreements --accept-package-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.28000"
   ```
2. Open a new terminal so it finds `cargo`.
3. Install the test, coverage, and security tools once:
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

Pull requests run these same checks:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo coverage
cargo deny check
```

To auto-format all Rust files, run `cargo fmt`.

`cargo coverage` runs all automated tests and fails if they cover less than 70% of the lines in `src`. Windows open and close by themselves for about 30 seconds while it runs. For a quick check without windows, use `cargo test --locked`.

## Testing and Coverage

| Tests | Location | Run only these |
| --- | --- | --- |
| **Single functions**, with fixed examples | `tests\unit\*.rs` | `cargo test --locked` |
| **One specific test or module** | `tests\unit\*.rs` | `cargo test --locked <name>` (e.g. `percent_signs_are_escaped` or `drives`) |
| **Safety rules**, with thousands of random paths, drives and options | `tests\unit\script_random.rs` | `cargo test --locked script_random` |
| **Generated scripts**, executed in Command Prompt | `tests\unit\script.rs` | `cargo test --locked -- --ignored script_runs` |
| **The real application**: clicks its buttons, reads what it shows, and executes a saved script | `tests\app.rs` | `cargo nextest run --run-ignored all -E "binary(app)"` |
| **Command Prompt windows** stay open. Close them by hand. | `tests\unit\files.rs` | `cargo test -- --ignored command_windows` |

No test touches a real drive. Scripts only run on temporary drive letters that point to temporary folders, and commands that clear drives are replaced. The application tests cancel every question about running a script or about the `C:` drive.

> [!NOTE]
> Avoid running `cargo test -- --ignored` without a filter: it includes `command_windows_stay_open`, which opens real Command Prompt windows that must be closed by hand. `cargo coverage` leaves it out automatically.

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

## Security Scans

GitHub runs these on every pull request and once a week:

- **Dependencies:** `cargo-deny` checks for known vulnerabilities, unmaintained/unsound packages, and unexpected licenses. Settings are in `deny.toml`. Run it locally with `cargo deny check`.
- **Code:** CodeQL scans Rust code and GitHub Actions workflows for risky patterns. Results appear on the **Security** tab on GitHub.

Dependabot also opens weekly pull requests into `dev` for dependency and workflow updates (skipping routine version bumps for pinned `winsafe` while still allowing security updates).

## Project Files

| Path | Contents |
| --- | --- |
| `src\main.rs` | Binary entry point (`#![windows_subsystem = "windows"]`) |
| `src\lib.rs` | Internal library crate exposing modules for the binary and tests |
| `src\drives.rs` | Drive letter parsing and safety checks |
| `src\source.rs` | Source path checks |
| `src\script.rs` | Script generation |
| `src\files.rs` | Saving and running scripts |
| `src\logging.rs` | Log files |
| `src\messages.rs` | Message box texts |
| `src\ui` | Windows, controls and dialogs |
| `build.rs` | Icon, version information and manifest |
| `tests` | All tests: `tests\unit` for unit, random and script tests; `tests\app.rs` for real-app tests; `tests\support` for helpers |
| `.cargo\config.toml` | The `cargo coverage` and `cargo coverage-report` aliases |
| `.config\nextest.toml` | Test runner settings and concurrency groups |
| `deny.toml` | Dependency scan settings |
| `.github` | Automatic checks, scans, updates and releases |
| `RELEASING.md` | Versioning, changelog, tagging and release process |
