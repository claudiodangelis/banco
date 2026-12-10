# Banco Project

Banco is an open-source CLI project management tool that organizes notes, tasks,
bookmarks, and repositories as plain files on the filesystem.

Banco source and documentation: https://github.com/claudiodangelis/banco

---

## Providers

Providers are configured in `.banco/config.yml`. String values may reference
environment variables using `$VAR` or `${VAR}` — banco expands them at runtime.
Add a provider interactively with `banco provider add`, or edit the config file
directly. Add an `alias` field when configuring multiple providers of the same kind.

Every provider entry accepts two optional top-level fields: `enabled` (default
`true`) and `disabled_modules` (a list of module names to turn off for that
provider while leaving the rest active — e.g. sync GitHub issues but not
repositories). Setting `enabled: false` on a remote provider pauses it: a bare
`banco sync` skips it, `banco sync --all` or `banco sync <name>` still syncs it,
and its data stays in use. On the built-in `local` provider, `enabled: false`
turns every local module off; `disabled_modules` applies to `local` too.

### GitHub

```yaml
providers:
  - name: github
    # alias: github-work        # optional; required when adding a second github provider
    # disabled_modules: [repos] # optional; modules to turn off (tasks, repos)
    config:
      api_key: $GITHUB_TOKEN    # required
      # host: https://github.mycompany.com  # optional; for GitHub Enterprise
      projects:                 # required — or use projects_pattern (mutually exclusive)
        - myorg/my-project
      # projects_pattern: myorg/.*
```

### GitLab

```yaml
providers:
  - name: gitlab
    # alias: gitlab-work
    # disabled_modules: [repos] # optional; modules to turn off (tasks, repos)
    config:
      api_key: $GITLAB_TOKEN    # required
      # host: https://gitlab.mycompany.com  # optional; for self-hosted instances
      projects:                 # required — or use projects_pattern (mutually exclusive)
        - mygroup/my-project
      # projects_pattern: mygroup/.*
```

### Gerrit

Repositories only — a Gerrit review is code review rather than an issue, so there
is no `tasks` module. Repos are cloned over SSH; Gerrit's standard `commit-msg`
hook is installed automatically so pushes to `refs/for/*` carry a `Change-Id`.

```yaml
providers:
  - name: gerrit
    # alias: gerrit-work
    config:
      host: https://gerrit.example.com  # required; instance URL
      username: firstname.lastname       # required; used for the SSH clone URL
      # ssh_port: 29418                   # optional; default 29418
      # namespaced: true                  # optional; clone into the full project path (default false)
      projects:                          # required; explicit project paths
        - core/infra/my-service
```

### JIRA

Delegates to the `claude` CLI via the Atlassian Rovo MCP server — no API token
required in banco. The `claude` CLI must be installed and authenticated.

```yaml
providers:
  - name: jira
    # alias: jira-sre
    config:
      host: https://yourorg.atlassian.net  # required
      project: ENG                         # required; project key
      agent_backend: claude                # required; only supported value
      # labels:                            # optional; filter issues by label
      #   - SRE
```

---

## Rules for agents

### 1. Always start with `banco context`

Before doing anything, run `banco context` to get a complete JSON snapshot of
the project state:

```sh
banco context
```

The output contains:

- **providers** — the list of active providers (local, github, gitlab, …)
- **modules** — each provider's modules (tasks, notes, bookmarks, repos)
- **labels** — the schema of metadata fields available on each module's items
- **items** — the current list of items in each module, each carrying its
  metadata fields

Items synced from remote providers (GitHub, GitLab) include a **metadata**
block with the following fields:

- `status` — current state of the item (`open` or `closed`)
- `tags` — labels attached to the item on the remote

Use these fields to make informed decisions: prioritize open items, filter by
tag, skip closed issues when the task is about active work, etc. The `labels`
array on each module lists every available field and its allowed values —
always read it before filtering or sorting items.

Read the context every time before answering questions about the project state
or before constructing any command. Never assume the state from memory alone.

### 2. Create items with `banco new`; move existing ones by the layout

All items (notes, tasks, bookmarks, repositories) **must** be created through
`banco new`. Never create item files by hand — banco manages naming, numbering,
templates and placement.

Existing **local** items may be moved, renamed or edited by hand, as long as the
result follows the layout under "Directory structure":

- **Tasks:** change status by moving the file between `backlog/`, `doing/` and
  `done/`. When renaming, keep the number prefix (`0007 - `): it is the task's
  identity, and `banco new` relies on it for the next number.
- **Notes:** rename the file, or retag it by moving it to another label folder
  under `notes/local/` (create the folder if needed).
- **Bookmarks:** edit the line in its group file, keeping the
  `- [name](url)` format; regroup by moving the line to another group file.
- **Repos:** rename the directory under `repos/local/`.

Never move, rename or create files under a remote provider's directories (e.g.
`tasks/github/`, `repos/gitlab/`): `banco sync` manages them, and remote
providers are pull only. Change the item on the remote, then run `banco sync`.

After moving or renaming anything, run `banco check` and fix what it reports.

### 3. Derive every command from the context

The `labels` array in `banco context` output specifies exactly which parameters
each module accepts. For `enum` labels it also lists the allowed values. Always
inspect the context before building a `banco new` command so you pass the
correct label keys and values.

Example context excerpt:

```json
{
  "name": "tasks",
  "labels": [
    {
      "name": "status",
      "type": "enum",
      "values": ["backlog", "doing", "done"],
      "description": "Status of the task"
    }
  ]
}
```

From this you know that `banco new task` accepts `-l status=<value>` where
`<value>` must be one of `backlog`, `doing`, or `done`. Passing an invalid
value causes the command to fail. Always derive valid values from the context
— never guess.

---

## Commands

### `banco context`

Returns a minified JSON summary of the current project state. This is the
authoritative source of truth for the project — use it before every action.

```sh
banco context           # minified JSON (default, preferred for agents)
banco context --pretty  # pretty-printed for human reading
```

### `banco new <module>`

Creates a new item in the given module. Use `-n` for the name and
`-l key=value` for each label. Derive available modules and label values from
`banco context`.

```sh
banco new note -n "My note" -l "label=meetings"
banco new task -n "Fix login bug" -l "status=backlog"
banco new project -n "moderation"   # a sub project: a full banco project under projects/<name>/
```

**Do not invent label names or values.** Only use what the context reports.

### `banco sync [provider]`

Pulls data from configured remote providers and writes it to the filesystem.

```sh
banco sync                                    # sync all providers, except paused ones
banco sync --all                              # sync all providers, paused ones included
banco sync github                             # sync a specific provider by name or alias (even if paused)
banco sync github --module tasks              # sync only the tasks module
banco sync github --module repos              # sync only the repos module
banco sync github --pattern "myorg/frontend"  # sync only projects matching regex
```

Use `--module` and `--pattern` together to narrow a sync to exactly the data you need.

### `banco search <query>`

Searches notes and tasks (by file name and content) and repos (by name). Use it
to find items instead of reading files by hand. Filter with `-m` (modules:
`notes`, `tasks`, `repos`) and `-p` (providers, by name or alias); both take
comma-separated lists.

```sh
banco search "login bug" --json                  # JSON: hits plus counts per module and provider
banco search "login bug" -m tasks -p github --json
```
{SUB_PROJECTS}
---

## Directory structure

{DIRECTORY_STRUCTURE}
