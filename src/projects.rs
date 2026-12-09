//! Sub projects: full banco projects living under `projects/<name>/` inside
//! another banco project. The parent owns the relationship — a sub project
//! stores nothing about its parent and works standalone. Each project only
//! knows its direct children; deeper levels are reached by asking each child
//! for its own children in turn.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The reserved top-level directory holding sub projects. Not a module: it has
/// no provider segment and is created on the first `banco new project`.
pub const DIR: &str = "projects";

/// A direct child of a project.
pub struct SubProject {
    pub name: String,
    pub path: PathBuf,
}

/// Whether `dir` is a banco project (it has a `.banco/` directory).
pub fn is_project(dir: &Path) -> bool {
    dir.join(".banco").is_dir()
}

/// Direct sub projects of `root`, sorted by name. Entries under `projects/`
/// that aren't banco projects are skipped (`check` reports them, see
/// [`invalid_entries`]).
pub fn children(root: &Path) -> Vec<SubProject> {
    let mut out: Vec<SubProject> = std::fs::read_dir(root.join(DIR))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let name = e.file_name().to_str()?.to_string();
            (!name.starts_with('.') && path.is_dir() && is_project(&path)).then_some(SubProject { name, path })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Sub projects to cover from `root`: direct children, or the whole subtree
/// when `recursive`. Each entry pairs the project path relative to `root`,
/// without the `projects/` segments (e.g. `interviews/techlead`), with its
/// absolute directory. Parents come before their children.
/// A project reached through a symlink loop (or twice through two symlinks)
/// is listed once and not descended into again.
pub fn descendants(root: &Path, recursive: bool) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut visited = Visited::new(root);
    collect(root, "", recursive, &mut visited, &mut out);
    out
}

fn collect(root: &Path, prefix: &str, recursive: bool, visited: &mut Visited, out: &mut Vec<(String, PathBuf)>) {
    for child in children(root) {
        if !visited.first_visit(&child.path) {
            continue;
        }
        let rel = if prefix.is_empty() { child.name.clone() } else { format!("{prefix}/{}", child.name) };
        out.push((rel.clone(), child.path.clone()));
        if recursive {
            collect(&child.path, &rel, true, visited, out);
        }
    }
}

/// Projects already reached during a recursive walk, by canonical path, so a
/// symlink pointing back up the tree can't make the walk loop forever.
pub struct Visited(HashSet<PathBuf>);

impl Visited {
    /// Start a walk at `root`, which counts as visited.
    pub fn new(root: &Path) -> Self {
        let mut v = Visited(HashSet::new());
        v.first_visit(root);
        v
    }

    /// Record `dir`; false if it was already visited.
    pub fn first_visit(&mut self, dir: &Path) -> bool {
        self.0.insert(dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()))
    }
}

/// Entries directly under `projects/` that aren't banco projects: plain files
/// and directories without `.banco/`. Hidden entries are ignored.
pub fn invalid_entries(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root.join(DIR))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .filter(|p| !(p.is_dir() && is_project(p)))
        .collect();
    out.sort();
    out
}

/// Reject names that can't be a single, visible directory under `projects/`.
pub fn validate_name(name: &str) -> anyhow::Result<()> {
    if name.trim().is_empty() {
        anyhow::bail!("project name must not be empty");
    }
    if name.trim() != name {
        anyhow::bail!("project name must not start or end with whitespace");
    }
    if name.starts_with('.') {
        anyhow::bail!("project name must not start with '.'");
    }
    if sanitize_filename::sanitize(name) != name {
        anyhow::bail!("project name contains characters not valid in a directory name: '{name}'");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty directory under the system temp dir.
    fn tempdir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("banco-test-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mkproject(dir: &Path) {
        std::fs::create_dir_all(dir.join(".banco")).unwrap();
    }

    /// work/projects/{moderation, interviews/projects/{manager, techlead}},
    /// plus a plain dir, a file and a hidden entry under work/projects.
    fn fixture() -> PathBuf {
        let root = tempdir("projects");
        mkproject(&root);
        mkproject(&root.join("projects/moderation"));
        mkproject(&root.join("projects/interviews"));
        mkproject(&root.join("projects/interviews/projects/manager"));
        mkproject(&root.join("projects/interviews/projects/techlead"));
        std::fs::create_dir_all(root.join("projects/plain")).unwrap();
        std::fs::write(root.join("projects/stray.txt"), "").unwrap();
        std::fs::create_dir_all(root.join("projects/.hidden")).unwrap();
        root
    }

    fn rels(v: Vec<(String, PathBuf)>) -> Vec<String> {
        v.into_iter().map(|(r, _)| r).collect()
    }

    #[test]
    fn children_are_direct_banco_projects_only() {
        let root = fixture();
        let names: Vec<String> = children(&root).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["interviews", "moderation"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_projects_dir_means_no_children() {
        let root = tempdir("empty");
        assert!(children(&root).is_empty());
        assert!(invalid_entries(&root).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn descendants_one_level_or_whole_tree() {
        let root = fixture();
        assert_eq!(rels(descendants(&root, false)), ["interviews", "moderation"]);
        assert_eq!(
            rels(descendants(&root, true)),
            ["interviews", "interviews/manager", "interviews/techlead", "moderation"]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlink_loops_are_walked_once() {
        let root = fixture();
        // interviews/projects/loop -> work: a sub project pointing back at the root.
        std::os::unix::fs::symlink(&root, root.join("projects/interviews/projects/loop")).unwrap();
        assert_eq!(
            rels(descendants(&root, true)),
            ["interviews", "interviews/manager", "interviews/techlead", "moderation"]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_entries_are_files_and_non_projects() {
        let root = fixture();
        let names: Vec<String> = invalid_entries(&root)
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["plain", "stray.txt"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn name_validation() {
        for ok in ["moderation", "system design", "q1-2026"] {
            assert!(validate_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "  ", " lead", "a/b", "..", ".hidden", "a\\b"] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
    }
}
