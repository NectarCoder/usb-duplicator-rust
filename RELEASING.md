# Versioning and releases

## Version numbers

Versions follow [Semantic Versioning](https://semver.org/). The version is only set in `Cargo.toml`. The window title, About window, log and file properties all read it from there.

| Part | Change it for | Example |
| --- | --- | --- |
| Major | Breaking changes or a rewrite | `1.1.0` → `2.0.0` |
| Minor | New features | `2.0.0` → `2.1.0` |
| Patch | Only bug fixes | `2.0.0` → `2.0.1` |
| `-beta.N` | Test builds. Features may still change. | `2.1.0-beta.1` |
| `-rc.N` | Release candidates. Only bugs are fixed. | `2.1.0-rc.1` |

`N` starts at 1 and goes up with every published build. Small releases can skip betas and release candidates.

Tags are the version with a `v` in front, such as `v2.0.0-beta.1`. `Cargo.toml` does not use the `v`.

## Branches

| Branch | Contents | Tags |
| --- | --- | --- |
| `main` | Stable releases | Final versions |
| `dev` | Work on the next version | Betas and release candidates |
| `feat-*`, `fix-*` | One feature or fix, created from `dev` | None |
| `release-*` | The version change for one release | None |

## What is automatic

| You do this | GitHub Actions does this |
| --- | --- |
| Open or update a pull request into `dev` or `main` | Runs the checks and security scans from the [README](README.md#development) and shows the results on the pull request. The checks fail if the tests cover less than 70% of the code. |
| Nothing, every week | Repeats the security scans, and opens pull requests into `dev` for new versions of the dependencies |
| Push a version tag | Makes sure that the tag matches `Cargo.toml`, builds the `.exe`, and creates a draft release with the changelog section and the `.exe`. Betas and release candidates are marked as pre-releases. |

Choosing the version, writing the changelog, merging, tagging and publishing the draft are always done by hand. The commit in the About window and log is added by `build.rs` in every build.

## Everyday changes

1. Create a `feat-*` or `fix-*` branch from `dev`.
2. If users will notice the change, describe it under `Unreleased` in `CHANGELOG.md`.
3. Merge the branch into `dev` with a pull request, once its checks have passed.

Do not change the version. It only changes when a build is published.

## Publish a beta or release candidate

The examples use `2.0.0-beta.2`.

1. Create the branch `release-2.0.0-beta.2` from `dev`.
2. Set the version in `Cargo.toml`, then run `cargo build` to update `Cargo.lock`.
3. In `CHANGELOG.md`, rename `Unreleased` to the version and date, and add a new empty `Unreleased` section above it.
4. Commit as `chore: Release 2.0.0-beta.2` and merge into `dev` with a pull request, once its checks have passed.
5. Tag the merged commit. Pushing the tag starts the release workflow.
   ```sh
   git switch dev
   git pull
   git tag -a v2.0.0-beta.2 -m "USB Duplicator 2.0.0 Beta 2"
   git push origin v2.0.0-beta.2
   ```
6. When the workflow is done, open the draft on the **Releases** page on GitHub. Download the `.exe` and try it out.
7. Publish the draft. Until then, only people with write access to the repository can see it.

Never move or reuse the tag of a published release. If a published build is broken, publish the next number.

If the workflow fails or the draft is not good enough, nothing has been published yet, so the tag can be used again. Delete the draft on GitHub if there is one, delete the tag, fix the problem in `dev`, and continue from step 5:

```sh
git push origin --delete v2.0.0-beta.2
git tag -d v2.0.0-beta.2
```

## Publish a final version

The examples use `2.0.0`.

1. Follow steps 1 to 4 above with the version `2.0.0`. In `CHANGELOG.md`, sum up the changes since the last final version.
2. Merge `dev` into `main` with a pull request. Use **Create a merge commit**, not squash or rebase, so that both branches keep the same history.
3. Tag `main`:
   ```sh
   git switch main
   git pull
   git tag -a v2.0.0 -m "USB Duplicator 2.0.0"
   git push origin v2.0.0
   ```
4. Try out and publish the draft as in steps 6 and 7 above.
5. Merge `main` back, so that `dev` contains the new tag:
   ```sh
   git switch dev
   git pull
   git merge main
   git push
   ```

## Urgent fixes

To fix a final version while `dev` already contains unfinished work:

1. Create a `fix-*` branch from `main` instead of `dev`.
2. Fix the bug, set the next patch version, such as `2.0.1`, and update `CHANGELOG.md`.
3. Merge the branch into `main` with a pull request, then follow steps 3 to 5 above. When merging into `dev`, keep the version of `dev` if there is a conflict.

## Find out which commit a build is from

Every commit between two releases has the version of the last one. The About window and the first line of the log therefore also show the commit, such as `2.0.0-beta.1 (9f8e7d6)`. `-modified` after the commit means that the build contained uncommitted changes, so never publish such a build.

Git can tell how far a commit is from the last release:

```sh
git describe --tags 9f8e7d6
```

For example, `v2.0.0-beta.1-4-g9f8e7d6` is 4 commits after beta 1. The `g` stands for Git.

To list the newest versions first, set the sort order once per computer. Otherwise, final versions are listed below their own betas.

```sh
git config --global versionsort.suffix -
git tag --sort=-v:refname
```
