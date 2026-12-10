# agent-guide

Prints the instructions for AI agents working in the project, as markdown.

```sh
banco agent-guide
```

The project's `.banco/BANCO.md`, which agents load through `AGENTS.md` / `CLAUDE.md`, tells them
to run this command first. See [Agents](../agents.md).

The guide covers the rules for agents (start with [`banco context`](context.md), create items only
with [`banco new`](new.md), derive labels from the context), the main commands, how to configure
providers, and the project's directory structure.

It is built when the command runs, so it always matches the installed banco version and the
project's current state:

- the directory structure lists only the local modules enabled in `.banco/config.yml`
- a section about [sub projects](../concepts/projects.md) is included only when the project has a
  `projects/` directory

Run outside a banco project, it fails with an error.
