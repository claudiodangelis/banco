# search

Searches `notes` and `tasks` (by file name and content) and repositories (by name). Matching is
a case-insensitive substring match.

```sh
banco search <query> [--module <names>] [--provider <names>] [--recursive] [--json | --pretty]
```

```sh
banco search "login bug"                          # search everything
banco search "login bug" -m tasks,notes           # only tasks and notes
banco search "login bug" -m tasks -m notes        # same, with the flag repeated
banco search "login bug" -p github -m tasks       # only GitHub tasks
banco search "login bug" --json                   # JSON output, for agents
```

The same search powers the [web interface](serve.md#search).

## Options

| Option | Description |
| --- | --- |
| `--module <names>`, `-m <names>` | Only search these modules: `notes`, `tasks`, `repos`. Comma-separated or repeated. |
| `--provider <names>`, `-p <names>` | Only search these providers, by name or alias (e.g. `local`, `github`, `gitlab-work`). Comma-separated or repeated. |
| `--recursive`, `-r` | Also search every [sub project](../concepts/projects.md) below this one, down the whole tree |
| `--json` | Print the result as minified JSON |
| `--pretty` | Print the result as pretty-printed JSON (implies `--json`) |

An unknown module or provider is an error. Known providers are `local`, every provider in
`.banco/config.yml`, and any provider directory found on disk under a searchable module.

Bookmarks are not searched; use [`browse`](browse.md) to find them.

## Output

By default, one line per hit (`provider · module  title  path`), followed by a snippet around
the first match for notes and tasks. Hits from a sub project are prefixed with its path, e.g.
`[interviews/techlead]`. Hits are ordered by project (the current one first), provider, module,
and title.

With `--json`, the output is an object with the matching `hits` and the `counts` of hits per
module and per provider:

```json
{
  "hits": [
    {
      "path": "tasks/github/myorg/my-project/42-fix-login-bug.md",
      "title": "42-fix-login-bug",
      "module": "tasks",
      "provider": "github",
      "snippet": "…users can't log in after the password reset…",
      "kind": "doc"
    }
  ],
  "counts": {
    "modules": { "notes": 3, "repos": 0, "tasks": 1 },
    "providers": { "github": 1, "local": 3 }
  }
}
```

`kind` is `doc` for notes and tasks, and `repo` for repositories.

Every searchable module that has a directory, and every known provider, appears in `counts`, even
with zero hits. `local` is left out when the local provider is turned off and has no data left on
disk. Each
count applies only the *other* filter: with `--module tasks`, the module counts still show how many
notes and repos matched, while the provider counts only include tasks. This lets you see where the
matches are before narrowing down.

## Sub projects

`banco search` covers the current project only. With `--recursive` / `-r`, it also searches every
[sub project](../concepts/projects.md) below it, at every level. A hit from a sub project
has a `project` field with the sub project's path (without the `projects/` segments) and a `path`
relative to the project the search ran in:

```json
{
  "path": "projects/interviews/projects/techlead/notes/local/system design.md",
  "project": "interviews/techlead",
  "title": "system design",
  "module": "notes",
  "provider": "local",
  "snippet": "",
  "kind": "doc"
}
```

`project` is omitted for hits in the current project. Provider filters (`-p`) apply in every
searched project, and a provider is known if any searched project knows it.

The web interface always searches the current project only (it has no `-r`), since it doesn't serve sub projects.
