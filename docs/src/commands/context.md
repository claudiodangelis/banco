# context

Outputs a minified JSON summary of the project state to stdout. Intended primarily for agents —
run it to give an AI assistant full context about the project contents.

```sh
banco context           # or: banco ctx
banco context --pretty  # pretty-print the JSON output
banco context -r        # include each sub project's full context, down the whole tree
```

## Output format

```json
{
  "project": "name of the dir",
  "providers": [
    {
      "name": "local",
      "modules": [
        {
          "name": "notes",
          "parameters": [
            {
              "name": "label",
              "type": "string",
              "description": "Optional nested path used as a tag (e.g. meetings/2026)"
            }
          ],
          "items": [
            {
              "name": "My first note",
              "label": "meetings"
            }
          ]
        }
      ]
    }
  ]
}
```

## Sub projects

When the project has [sub projects](../concepts/projects.md), the output gains a top-level
`projects` field. By default it lists the direct sub projects by name only:

```json
{
  "project": "work",
  "providers": [ … ],
  "projects": [
    { "project": "interviews" },
    { "project": "moderation" }
  ]
}
```

With `--recursive` / `-r`, each entry is that sub project's full context — the same structure,
as if `banco context` had been run inside it — including its own `projects`, down the whole tree:

```json
{
  "project": "work",
  "providers": [ … ],
  "projects": [
    {
      "project": "interviews",
      "providers": [ … ],
      "projects": [
        { "project": "manager", "providers": [ … ] },
        { "project": "techlead", "providers": [ … ] }
      ]
    },
    { "project": "moderation", "providers": [ … ] }
  ]
}
```

`projects` is omitted when there are none, at every level. A recursive context can get large on a
big tree: it includes every item, and every repository's git status, at every level.
