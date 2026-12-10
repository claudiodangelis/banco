# new

Creates a new item in a module that supports the `new` capability.

```sh
banco new note -l 'label=some/nested/path' -n 'My note'
```

Pass `-n` for the item name and `-l key=value` for each label. Run without flags to use the
interactive TUI, which prompts for all required fields and offers to open the new item in
`$EDITOR` when done.

When passing a value for an `enum` label via `-l`, the value must be one of the allowed strings
defined by the module. Passing an invalid value will cause the command to fail with an error.

## Sub projects

`banco new project` creates a [sub project](../concepts/projects.md): a full banco project under
`projects/<name>/`, set up as `banco init` would.

```sh
banco new project -n moderation
```

The name must be a valid directory name, must not start with `.`, and must not already exist.
Projects take no labels. Without `-n`, banco prompts for the name. Creating the first sub project
also creates `projects/`; from then on, [`banco agent-guide`](agent-guide.md) includes a section
about sub projects.
