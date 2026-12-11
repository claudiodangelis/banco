# Local

The local provider is built in and enabled by default. It is added to `.banco/config.yml`
automatically on `banco init`. Items are not synchronized with any external service — they are
plain files and directories on your filesystem, managed entirely by you.

## Modules

| Module      | Directory            | Items                               | Parameters                                                                  |
| ----------- | -------------------- | ----------------------------------- | --------------------------------------------------------------------------- |
| `tasks`     | `tasks/local/`       | Markdown files, prefixed `0001 -`   | `status` (enum: `backlog` / `doing` / `done`)                               |
| `notes`     | `notes/local/`       | Markdown files                      | `label` (string, optional — nested tag, e.g. `meetings/2026`)               |
| `bookmarks` | `bookmarks/local/`   | `- [name](url)` lines in group files | `group` (string, optional — group file, default `default`), `url` (string) |
| `repos`     | `repos/local/`       | Directories, `git init` on create   | —                                                                           |

Any of these modules can be turned off with the top-level
[`disabled_modules`](../concepts/providers.md) field on the local provider entry — e.g.
`disabled_modules: [bookmarks, repos]`. A disabled local module is omitted from `banco context`
and `banco browse`, and `banco new <module>` will refuse to create items in it. Existing files
are left untouched. Setting `enabled: false` on the local provider entry turns every local module
off at once — useful for a
[project that only holds sub projects](../concepts/projects.md#projects-that-only-hold-sub-projects).

For repositories hosted on GitHub, GitLab or Gerrit, use the matching
[provider](../concepts/providers.md) instead of `repos/local/`.
