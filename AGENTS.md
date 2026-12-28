# AGENTS.md

USB Duplicator is a native Windows desktop app that generates batch scripts to copy data to many USB drives. It is written in Rust (edition 2024) and uses Win32 controls through WinSafe. It is Windows-only and ships as a single `.exe`.

**The generated scripts can erase drives** with `RMDIR /S /Q` and `ROBOCOPY /MIR`. A small mistake in script generation can destroy a user's data, so correctness there matters more than anything else.

## Commands

Run these before you call a change finished. Pull requests run the same checks.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo coverage
cargo deny check
```

`cargo coverage` runs all tests, including those that execute real scripts and those that click through the real app. It fails below 70% line coverage. Windows appear on the screen while it runs. [DEVELOPMENT.md](DEVELOPMENT.md) explains how to install the tools.

- Quick check without windows: `cargo test --locked`
- Run a single test: `cargo test --locked percent_signs_are_escaped`
- Build the release `.exe`: `cargo build --release --locked`
- Do not run `cargo test -- --ignored` without a filter. It includes `command_windows_stay_open`, which opens windows that a person must close. `cargo coverage` leaves it out.

## Safety rules

Never weaken these without being asked to:

- A script without clearing must not contain `RMDIR`, `/MIR` or `/PURGE`.
- A script stops before deleting anything if the source does not exist.
- The source drive can never be a destination.
- Saving or running a script that targets `C:` needs an extra confirmation.
- The preview shows exactly what is saved or run. Both use the applied `Job`, not the current state of the controls.

When working on scripts:

- Never run a generated script, or click **Run Instantly**, against real drive letters. Use the `script_runs` tests and their `TestDrive`.
- Tests of the app must cancel **Run Instantly** and every question about `C:`. `Dialog::ok` in `tests/support/app.rs` refuses to confirm them. Do not work around that.
- Test paths with spaces, `%`, `&`, parentheses and non-English characters, and whole drives such as `D:\`. Test sequential and parallel copying, because parallel commands are read twice by Command Prompt.
- Scripts are UTF-8 without a byte order mark and use `\r\n` line endings.

## Code structure

[DEVELOPMENT.md](DEVELOPMENT.md#project-files) lists what each file does. The main split:

- `src/*.rs` and `src/source/` contain the logic. Keep it independent of the controls, so that it can be tested without a window.
- `src/ui/` contains the windows and controls. `main_window.rs` connects them to the logic.

UI rules that are easy to miss:

- WinSafe closes the app if an event handler returns an error. In the main window, wrap actions in `handler`, which shows the error instead. `on_click` and `on_menu` already do that.
- Read text from controls with `text::read`, not WinSafe's `text()` or `GetWindowText()`.
- Create controls with `Layout`. Positions are in pixels at 100% scaling. Create a group box after the controls inside it.
- `tests/app.rs` finds controls by their text. Update it if you change a label or title.
- Text that does not fit its control is cut off without a warning. After changing text or sizes, look at the result in the running app.

## Code style

- Follow the existing code: small functions, and short comments that explain why something is done, not what it does.
- Every module starts with a `//!` comment.
- Every `unsafe` block needs a `// SAFETY:` comment, and every lint `allow` needs a `reason`.
- Unit tests are in `tests/unit/`, not in `src/`. Use `#[rstest]` with named cases instead of a loop over inputs.
- If a random test fails, commit the file that it adds to `proptest-regressions` together with the fix.
- Name tests after the behaviour they check, such as `existing_data_is_only_deleted_on_request`.
- Fix the cause of a failing test. Do not delete, ignore or loosen the test to make it pass, and do not lower the coverage limit.

## Dependencies

- Ask before adding a dependency.
- `winsafe` is pinned to an exact version because minor versions can change its API. Do not upgrade it as part of another change. Check the API of the pinned version, not the latest one.

## Git and releases

- Create `feat-*` and `fix-*` branches from `dev`, and open pull requests into `dev`. `main` only contains stable releases.
- Commit messages look like `fix: Ask before overwriting an existing file`. Use `feat`, `fix`, `refactor`, `docs` or `chore`.
- Do not add AI attribution to commits or pull requests.
- Do not commit, push or tag unless asked. Pushing a `v*` tag starts a release.
- Do not change the version in `Cargo.toml` unless asked to prepare a release. Follow [RELEASING.md](RELEASING.md) for that.
- If users will notice a change, add it under `Unreleased` in `CHANGELOG.md`. Update the README if it describes the changed behaviour.
