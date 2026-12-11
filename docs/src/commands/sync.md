# sync

Pulls data from configured remote providers and writes it to the local filesystem.

```sh
banco sync                                     # sync all configured providers, except paused ones
banco sync --all                               # sync all configured providers, paused ones included
banco sync <name>                              # sync a specific provider by name or alias (even if paused)
banco sync <name> --module tasks               # sync only the tasks module
banco sync <name> --module repos               # sync only the repos module
banco sync <name> --pattern "myorg/frontend"   # sync only projects matching regex
banco sync <name> --jobs 10                     # clone/fetch up to 10 repos at once
```

`--module` and `--pattern` can be combined: `banco sync github --module tasks --pattern "myorg/.*"`.

Sync is non-destructive: it never deletes or overwrites existing files.

With no remote providers configured, a bare `banco sync` prints a notice and exits successfully,
so it is safe to run in any project, including one that only holds sub projects. Naming a provider
that isn't configured is still an error.

## Paused providers

A provider configured with `enabled: false` is *paused*: a bare `banco sync` skips it (printing a
notice), while `banco sync --all` or `banco sync <name>` still syncs it. Its data stays in use —
it is still listed by `context`, `browse` and the dashboard, and `tidy` does not flag it. This is
useful for providers that are only reachable some of the time, e.g. behind a VPN.

## Options

| Option | Description |
| --- | --- |
| `--all`, `-a` | Also sync paused providers (`enabled: false`). Has no effect when a provider name is given, since a named provider is always synced. |
| `--module <tasks\|repos>`, `-m` | Limit sync to a single module; skips the other. Useful when you only want to fetch issues without cloning repos, or vice versa. |
| `--pattern <regex>` | Only sync projects whose path (`owner/repo` for GitHub, `namespace/project` for GitLab, the project path for Gerrit) matches this regex. Applied on top of the project list already defined in the provider config. Not applicable to Jira. |
| `--jobs <n>`, `-j <n>` | Number of repos to clone/fetch concurrently. Defaults to `6`. Repo syncing is network-bound, so this is a small fixed value rather than something derived from CPU cores — raising it mainly risks tripping the remote's connection or rate limits. |

## Sync state

After each successful sync, banco writes a timestamp to `.banco/sync-state/<provider>`. This
records when the last sync completed and is available for informational purposes. The state file
is only written on success, so a failed sync is retried in full on the next run.

## Tasks (issues)

Syncing tasks is a two-phase process: **fetch** then **reconcile**.

**Phase 1 — fetch.** Only open/non-done issues are pulled from the remote. The full set of
currently-open issues is always retrieved.

**Phase 2 — reconcile.** After writing the fetched issues, banco scans every local task file. Any
task whose ID was *not* in the fetched set and whose local status is not already done/closed is
marked done/closed — it was completed on the remote and simply disappeared from the open results.

| Situation                              | Action                                                  |
| -------------------------------------- | ------------------------------------------------------- |
| Issue not yet on disk                  | Creates a new file with frontmatter and initial content |
| Issue title changed                    | Renames the file; body content is untouched             |
| Status or labels changed               | Updates frontmatter block; body content is untouched    |
| Issue unchanged                        | Does nothing                                            |
| Local open task absent from remote set | Marks the local file as done/closed                     |

## Repos

| Situation            | Action                         |
| -------------------- | ------------------------------ |
| Repo not yet on disk | Clones via SSH                 |
| Repo already on disk | Runs `git fetch --all --prune` |

Within a provider, repos are cloned/fetched in parallel (see `--jobs`); git's own
progress output is suppressed in favour of a single summary line. A failed clone
aborts the sync; a failed fetch on an existing repo is reported as a warning and
does not stop the run.
