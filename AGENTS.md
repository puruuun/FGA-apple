# FGA-apple

Read the [design](docs/design/0001-rust-core.md) and [progress](docs/progress.md) for scope. Follow the [development guide](docs/agents/development.md) and [test requirements](docs/agents/testing.md) for the paths you touch.

## Changes

- Keep edits in the assigned paths on your own branch and worktree. Open a PR against `main`. Never push to `main`. Only the coordinator may merge with explicit owner authorization after review and CI. A reviewer reports findings without changing the submitted branch.
- Keep `fga/` read-only, including during experiments. Put temporary Kotlin comparisons in `host/` and remove them before committing. Outside the checkout, put scratch files in a directory named for the branch.
- All worktrees share Git state. Never deinitialize submodules, change shared Git configuration, remove another worker's branch or worktree, or force cleanup. Check unpublished commits, modified, untracked and ignored files before removing your own worktree.
- Support every server. Follow the original conditions for each server and fall back to `En` for missing templates. Confirm new scope with the owner.
- Prefer self-explanatory code. Reserve comments for a constraint, measured value, compatibility detail or design reason that the code cannot express. Cite the source where applicable.

## Safety

- Do not operate a phone, game, board, frame source, signing, installation or repository settings. A build never authorizes an upload or device run.
- Tests, including mutations, must never open a serial port, contact a board or frame source, or send input. Inject realistic fakes before hardware or network objects can be constructed.
- Never commit game screens, recordings, exported battle configs, signing identities, device identifiers, private addresses or secrets. Keep them out of reports, PRs and CI artifacts.

## Evidence

- Verify behavior by execution. Follow the risk-based mutation rules in the [test guide](docs/agents/testing.md). Never weaken expectations or thresholds to get a pass.
- Run the relevant checks before pushing. Report the tested commit, fresh counts, failures, skips and anything unverified. Cached results, comments and earlier reports are insufficient.
- Diagnose and retry ordinary errors within scope. Request required permissions through the normal channel. Stop the affected step if blocked, report the exact error with secrets redacted, and continue independent safe work. Never bypass restrictions or install software without authorization.
- Report to the owner in Korean. Write commits and PRs in English.
