
---

## Sub projects

This project contains sub projects under `projects/<name>/`. Each one is an
independent banco project, with its own config, items and agent files.

- `banco context` lists the direct sub projects by name in a top-level
  `projects` field. `banco context -r` nests each sub project's full context,
  in the same structure, down the whole tree.
- `banco search` covers this project only; add `-r` to also search every sub
  project below it. Hits from a sub project carry a `project` field
  (e.g. `interviews/techlead`) and a `path` relative to this project.
- To find something anywhere below this project, use `banco search -r`.
- `banco new`, `banco sync`, `banco check` and `banco tidy` only act on the
  current directory. To work on a sub project's items, `cd projects/<name>` and
  run `banco context` there before anything else.
