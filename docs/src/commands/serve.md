# serve

Serves a read-only web interface for the current project.

```sh
banco serve
```

By default it binds to `127.0.0.1:1985` and opens the page in your browser. The server runs
until you stop it with `Ctrl+C`.

## Options

| Flag | Default | Description |
|---|---|---|
| `--port <PORT>` | `1985` | Port to bind to |
| `--bind <ADDR>` | `127.0.0.1` | Address to bind to |
| `--no-open` | off | Do not open the browser automatically |

```sh
banco serve --bind 0.0.0.0 --port 8080 --no-open
```

## Sidebar

Every page has a sidebar on the left with:

- **Project header** — the project name (a link back to the dashboard), plus buttons to collapse
  every folder in the tree, open the [configuration](#configuration), toggle the theme, and hide
  the sidebar.
- **Search field** — submits to the [search](#search) page.
- **Module tree** — every module (`repos`, `tasks`, `notes`, `bookmarks`), then each provider
  that implements it, then its items, with counts at every level. Tasks are grouped by project
  for remote providers and by status otherwise (done/closed groups start collapsed); notes are
  grouped by label and bookmarks by group file. Paused providers (`enabled: false`) are flagged.
- **Sub projects** — when the project has [sub projects](../concepts/projects.md), a `projects/`
  node lists the direct ones by name. They aren't links: the server only serves its own project.
  Hovering one shows a reminder to run `banco serve` from inside `projects/<name>/` to browse it.

The tree remembers which nodes are open, highlights the current page, and keeps its scroll
position across navigation. Drag the sidebar's right edge to resize it (double-click to reset).
Visibility and width are remembered in the browser's `localStorage`. On narrow screens the
sidebar starts hidden and opens over the content.

## Configuration

The gear button in the sidebar opens a read-only view of `.banco/config.yml` (also available at
`/config`): one card per provider with its state (active, paused, enabled, or disabled), its
modules (disabled ones struck through), and its config values. Literal values of secret-looking
keys (`key`, `token`, `secret`, `password`) are redacted; environment variable references such as
`$GITHUB_TOKEN` are shown along with whether the variable is set. The effective YAML is shown at
the bottom, with the same redaction.

## Dashboard

The landing page lists every provider that has at least one non-empty module. Providers and
their modules are rendered as collapsible sections; the collapsed/expanded state is remembered
per section in the browser's `localStorage`.

- **notes / tasks** link to the rendered document.
- **tasks** are grouped by project (when present) and then by status.
- **bookmarks** link out to their stored URL.
- **repos** link to their [git history](#git-history).

## File view

Clicking a note or task opens its rendered Markdown. The renderer supports GFM tables, task
lists, strikethrough, and footnotes. Front matter is surfaced as a status badge and tags above
the document.

The page polls the file's modification time every two seconds and reloads automatically when
the file changes on disk, so an open tab stays in sync with edits made elsewhere.

Files in the project's top-level [`misc/`](../misc.md) directory are served under `/misc/`, so a
document can embed assets stored there — for example `![diagram](/misc/diagram.png)`.

### Go to popup

A **Go to** button in the bottom-right corner (or pressing `g`) opens a popup with:

- **Go to top** / **Go to bottom** — smooth-scroll shortcuts.
- **Table of contents** — built from the document's `#` through `######` headings, indented by
  level. Clicking an entry jumps to that heading.

Press `Escape`, click outside the popup, or press `g` again to close it.

## Git history

Clicking a repo opens a read-only history view listing its most recent commits, each showing
the subject, abbreviated hash, author, and date. At most 250 commits are shown; a notice appears
when the history is truncated.

## Search

The sidebar search field (or pressing `/` from any page) opens a full-text search over `notes` and
`tasks`, plus repositories matched by name. It uses the same search as [`banco search`](search.md),
limited to the current project (sub projects are not searched).
Document matches show a short snippet around the first hit and link to the file view; repo
matches link to the [git history](#git-history).

Below the search box, two rows of filter chips list every module that has a directory and every
known provider, with its number of hits. Click a chip to turn it off or back on; at least one chip per row stays on. Each row's
counts take the other row's filters into account, so a turned-off module still shows how many
hits it has. The query and filters are kept in the URL
(`/search?q=bug&module=tasks,notes&provider=github`), so reloading or bookmarking the page keeps
them.

The search is also available as a JSON endpoint at
`/api/search?q=<query>&module=<names>&provider=<names>`, where `module` and `provider` are
optional comma-separated lists. It returns the same JSON as `banco search --json`; an unknown
module or provider returns `400`.

## Keyboard shortcuts

| Key | Where | Action |
|---|---|---|
| `/` | any page | Focus the search box (the sidebar field, revealing the sidebar if hidden) |
| `g` | file view | Toggle the **Go to** popup |
| `Escape` | file view | Close the **Go to** popup |
