# init

Run `banco init` in an empty directory to set up a new Banco project.

Banco creates:

- The directory skeleton for each module (e.g. `tasks/local/backlog`, `tasks/local/doing`,
  `tasks/local/done`)
- A `misc/` directory for files not managed by banco
- `.banco/BANCO.md`, `AGENTS.md`, and `CLAUDE.md` for agentic workflows (see [Agents](../agents.md))

```sh
banco init
```

## Flags

### `--update`

Overwrites `.banco/BANCO.md` in an existing project with the version built into
the installed binary. All other project files are left untouched.

`.banco/BANCO.md` is a short pointer to [`banco agent-guide`](agent-guide.md), which prints the
up-to-date instructions, so it rarely changes. Run `--update` to switch projects created by older
banco versions, which copied the full instructions into the file, to the short one.

```sh
banco init --update
```

### `--recursive`, `-r`

With `--update`, also updates every [sub project](../concepts/projects.md) below this one, at
every level. Each updated file is listed. If a sub project can't be updated, the others are still
updated, and the command exits with an error.

```sh
banco init --update -r
```
