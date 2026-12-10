# Agents

Banco supports agentic workflows. Upon initialization, three files are created for agent context:

- `.banco/BANCO.md` — a short, banco-managed file that points agents to
  [`banco agent-guide`](commands/agent-guide.md) and `banco context`, and states the core rule
  (create items only with `banco new`). It is the same in every project and rewritten by
  `banco init --update`
- `AGENTS.md` — reads `.banco/BANCO.md` and is meant for user-defined instructions; never
  overwritten by banco
- `CLAUDE.md` — reads `AGENTS.md`; never overwritten by banco

The full instructions come from [`banco agent-guide`](commands/agent-guide.md), which prints them
for the installed banco version. Upgrading banco updates the instructions of every project at
once, with no file to regenerate. The guide instructs agents to:

- Run `banco context` first to get a JSON snapshot of the project state (providers, modules,
  items, and the labels required to build commands)
- Always use `banco new` to create items — never create item files by hand
- Move or rename existing local items by hand only following the layout (tasks between status
  folders keeping their number, notes between label folders, bookmark lines between group
  files), never touch files synced from remote providers, and run `banco check` afterwards
- Derive label names and values from the context rather than guessing
- Use `status` and `tags` metadata on synced provider items to make informed decisions — e.g.
  prioritize open issues, filter by label, skip closed tasks when working on active work

## Sub projects

Each [sub project](concepts/projects.md) gets its own `.banco/BANCO.md`, `AGENTS.md` and
`CLAUDE.md`, so it works standalone. When a project has sub projects, `banco agent-guide` adds a
section telling agents to find things below it with `banco search -r`, and to `cd` into a sub
project and run `banco context` there before working on its items.

Agents that load `CLAUDE.md` / `AGENTS.md` from parent directories as well (such as Claude Code)
also pick up the parent projects' files when working inside a sub project. Since `.banco/BANCO.md`
is only a few lines, reading it once per level costs little. Your own instructions in a parent's
`AGENTS.md` or `CLAUDE.md` apply inside its sub projects too.

## Upgrading older projects

Projects created before `banco agent-guide` existed have the full instructions copied into
`.banco/BANCO.md`, which go out of date as banco changes. Switch them to the short file with:

```sh
banco init --update      # this project
banco init --update -r   # this project and every sub project below it
```

## Skills

Banco can install agent skills into a project with `banco skills install <agent>`. For the
`claude` agent, skills are written to `.claude/skills/<skill-name>/SKILL.md` — the location
Claude Code discovers project skills from — so they become invokable immediately. See the
[skills command](commands/skills.md) for details.

## Example prompts

- How many tasks do I have in the backlog?
- Move task "Write full specs" to done
- Create a note about today's meeting in the meetings folder
- Show me all bookmarks tagged under tools/rust
- What tasks are currently in progress?
