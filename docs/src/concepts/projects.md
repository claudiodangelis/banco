# Sub projects

A **sub project** is a full banco project living inside another one, under `projects/<name>/`.
It has its own `.banco/config.yml`, modules, providers, items and agent files, and works on its
own: you can `cd` into it, move it, or clone it elsewhere, and every command behaves as in any
other project.

```
work/
├── .banco/
├── notes/
├── tasks/
├── misc/
└── projects/
    ├── moderation/        ← a banco project
    └── interviews/        ← a banco project with sub projects of its own
        └── projects/
            ├── manager/
            └── techlead/
```

Create one with [`banco new project`](../commands/new.md#sub-projects):

```sh
banco new project -n moderation
```

`projects/` is created with the first sub project. It is not a module: there is no provider
level (`projects/<name>/`, not `projects/local/<name>/`), and `disabled_modules` doesn't apply to
it.

## One level of awareness

A project knows only its **direct** sub projects: `work` knows `moderation` and `interviews`;
`interviews` knows `manager` and `techlead`. A sub project knows nothing about its parent.

By default, commands cover the current project only (`context` also lists the direct sub
projects by name); `--recursive` / `-r` extends `context` and `search` to the whole tree.

| Command | Default | `-r` |
| --- | --- | --- |
| [`context`](../commands/context.md#sub-projects) | own items, plus direct sub projects by name | own items, plus each sub project's full context, nested |
| [`search`](../commands/search.md#sub-projects) | the project only | the project and every sub project below it |

`new`, `sync`, `check`, `tidy`, `browse` and the dashboard act on the current project only. To
work with a sub project's items, run banco from inside its directory.

Entries under `projects/` that aren't banco projects (no `.banco/` inside) are ignored, and
[`banco check`](../commands/check.md#sub-projects) reports them. A sub project may be a symlink;
recursive commands follow it but visit each project only once, so a link pointing back up the tree
can't make them loop.

## Configuration

Sub projects don't inherit configuration. Each one has its own `.banco/config.yml`; use
`$VAR` expansion (e.g. `api_key: $GITHUB_TOKEN`) to share secrets without repeating them.

## Agents

Each sub project gets its own `.banco/BANCO.md`, `AGENTS.md` and `CLAUDE.md`. When a project has
sub projects, [`banco agent-guide`](../commands/agent-guide.md) includes a section explaining
them. To rewrite `.banco/BANCO.md` in a whole tree at once, run `banco init --update -r`.

## Web interface

[`banco serve`](../commands/serve.md#sidebar) lists the direct sub projects in the sidebar but
doesn't serve their files. Run `banco serve` from inside a sub project to browse it.
