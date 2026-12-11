//! Full-text search over the project, shared by `banco search` and the web UI
//! (`/api/search`). Matches are case-insensitive substrings: notes and tasks
//! match on file name and body, repos match on their directory name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config;

/// Searchable modules. Bookmarks are excluded — they aren't standalone
/// markdown documents.
pub const MODULES: &[&str] = &["notes", "tasks", "repos"];

/// Modules whose `.md` files are searched by name and body. Repos are searched
/// separately by directory name.
const DOC_MODULES: &[&str] = &["notes", "tasks"];

/// Which projects a search covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The project itself only (`banco search`, and the web UI).
    Project,
    /// The project and every sub project below it (`banco search -r`).
    Tree,
}

/// The projects a search runs over: `None` for the project itself, then each
/// sub project's path relative to `root` (without `projects/` segments, e.g.
/// `interviews/techlead`), paired with its directory.
fn searched_projects(root: &Path, scope: Scope) -> Vec<(Option<String>, PathBuf)> {
    let mut out = vec![(None, root.to_path_buf())];
    if scope == Scope::Tree {
        out.extend(
            crate::projects::descendants(root, true)
                .into_iter()
                .map(|(rel, dir)| (Some(rel), dir)),
        );
    }
    out
}

/// Which modules and providers to keep. An empty list means "all".
#[derive(Default)]
pub struct Filters {
    pub modules: Vec<String>,
    pub providers: Vec<String>,
}

impl Filters {
    fn keeps_module(&self, module: &str) -> bool {
        self.modules.is_empty() || self.modules.iter().any(|m| m == module)
    }

    fn keeps_provider(&self, provider: &str) -> bool {
        self.providers.is_empty() || self.providers.iter().any(|p| p == provider)
    }
}

#[derive(Serialize)]
pub struct SearchHit {
    /// Path relative to the root of the project the search ran in, so hits in
    /// sub projects start with `projects/<name>/…`.
    pub path: String,
    /// Sub project the hit comes from, relative to the searched project and
    /// without `projects/` segments (e.g. `interviews/techlead`). Omitted for
    /// hits in the searched project itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub title: String,
    pub module: String,
    pub provider: String,
    pub snippet: String,
    /// `"doc"` for markdown files, `"repo"` for repositories.
    pub kind: &'static str,
}

/// Hit counts per module and per provider. Each count applies the *other*
/// filter only, so a filtered-out module still reports how many hits it has.
/// Every searchable module with a directory on disk and every known provider
/// is listed, even at zero.
#[derive(Serialize)]
pub struct Counts {
    pub modules: BTreeMap<String, usize>,
    pub providers: BTreeMap<String, usize>,
}

#[derive(Serialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub counts: Counts,
}

/// Providers that search results can come from: the built-in `local` (unless
/// it is turned off), every other configured provider (by alias or name), and
/// any provider directory found on disk under a searchable module (e.g. data
/// left by a removed provider, or by `local` before it was turned off).
pub fn known_providers(root: &Path) -> BTreeSet<String> {
    let mut known = BTreeSet::new();
    match config::load(root) {
        Ok(cfg) => {
            if !cfg.providers.iter().any(|p| p.name == "local" && !p.enabled) {
                known.insert("local".to_string());
            }
            known.extend(
                cfg.providers
                    .iter()
                    .filter(|p| p.name != "local")
                    .map(|p| p.display_name().to_string()),
            );
        }
        Err(_) => {
            known.insert("local".to_string());
        }
    }
    for module in MODULES {
        let entries = std::fs::read_dir(root.join(module)).into_iter().flatten().filter_map(|e| e.ok());
        for entry in entries {
            if entry.path().is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    known.insert(name.to_string());
                }
            }
        }
    }
    known
}

/// Searchable modules whose directory exists in at least one project a search
/// covers. A project with every module off and no module directories (one
/// that only holds sub projects) lists none.
fn present_modules_in(root: &Path, scope: Scope) -> Vec<&'static str> {
    let projects = searched_projects(root, scope);
    MODULES
        .iter()
        .copied()
        .filter(|m| projects.iter().any(|(_, dir)| dir.join(m).is_dir()))
        .collect()
}

/// Known providers across every project a search covers.
fn known_providers_in(root: &Path, scope: Scope) -> BTreeSet<String> {
    searched_projects(root, scope)
        .iter()
        .flat_map(|(_, dir)| known_providers(dir))
        .collect()
}

/// Check that every filter value names a searchable module or a known provider
/// (in any project the search covers).
pub fn validate(root: &Path, filters: &Filters, scope: Scope) -> anyhow::Result<()> {
    for m in &filters.modules {
        if !MODULES.contains(&m.as_str()) {
            anyhow::bail!("unknown module '{m}'; searchable modules: {}", MODULES.join(", "));
        }
    }
    let known = known_providers_in(root, scope);
    for p in &filters.providers {
        if !known.contains(p) {
            if known.is_empty() {
                anyhow::bail!("unknown provider '{p}'; this project has no providers (use -r to search sub projects)");
            }
            let list: Vec<&str> = known.iter().map(|s| s.as_str()).collect();
            anyhow::bail!("unknown provider '{p}'; known providers: {}", list.join(", "));
        }
    }
    Ok(())
}

/// Search the project, and the sub projects `scope` covers, for `query`. An
/// empty query yields no hits (but still lists every module and provider in
/// the counts).
pub fn search(root: &Path, query: &str, filters: &Filters, scope: Scope) -> anyhow::Result<SearchResult> {
    let mut counts = Counts {
        modules: present_modules_in(root, scope).into_iter().map(|m| (m.to_string(), 0)).collect(),
        providers: known_providers_in(root, scope).into_iter().map(|p| (p, 0)).collect(),
    };

    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(SearchResult { hits: Vec::new(), counts });
    }

    let mut all = Vec::new();
    for (project, dir) in searched_projects(root, scope) {
        let mut hits = Vec::new();
        collect_docs(&dir, &needle, &mut hits)?;
        collect_repos(&dir, &needle, &mut hits);
        if project.is_some() {
            // Re-root paths at the searched project: `projects/<a>/projects/<b>/…`.
            let prefix = dir.strip_prefix(root).unwrap_or(&dir).to_string_lossy().replace('\\', "/");
            for h in &mut hits {
                h.path = format!("{prefix}/{}", h.path);
                h.project = project.clone();
            }
        }
        all.extend(hits);
    }

    for h in &all {
        if filters.keeps_provider(&h.provider) {
            *counts.modules.entry(h.module.clone()).or_default() += 1;
        }
        if filters.keeps_module(&h.module) {
            *counts.providers.entry(h.provider.clone()).or_default() += 1;
        }
    }

    let mut hits: Vec<SearchHit> = all
        .into_iter()
        .filter(|h| filters.keeps_module(&h.module) && filters.keeps_provider(&h.provider))
        .collect();
    // The searched project's own hits first (`None`), then by sub project.
    hits.sort_by(|a, b| {
        a.project
            .cmp(&b.project)
            .then(a.provider.cmp(&b.provider))
            .then(a.module.cmp(&b.module))
            .then(a.title.cmp(&b.title))
    });

    Ok(SearchResult { hits, counts })
}

fn collect_docs(root: &Path, needle: &str, hits: &mut Vec<SearchHit>) -> anyhow::Result<()> {
    let root_canon = root.canonicalize()?;
    for module in DOC_MODULES {
        let base = root.join(module);
        if !base.exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&base).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_file() || path.extension().map_or(true, |e| e != "md") {
                continue;
            }
            let content = match std::fs::read_to_string(path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let (_, body) = crate::providers::frontmatter::parse(&content);

            let title_match = title.to_lowercase().contains(needle);
            let body_pos = body.to_lowercase().find(needle);
            if !title_match && body_pos.is_none() {
                continue;
            }

            let rel = match path.strip_prefix(&root_canon).ok().or_else(|| path.strip_prefix(root).ok()) {
                Some(r) => r.to_string_lossy().replace('\\', "/"),
                None => continue,
            };
            // Provider is the first path segment under the module dir
            // (notes/local/… → local, tasks/github/owner/… → github).
            let provider = rel
                .strip_prefix(&format!("{module}/"))
                .and_then(|r| r.split('/').next())
                .unwrap_or("")
                .to_string();

            hits.push(SearchHit {
                path: rel,
                project: None,
                title,
                module: module.to_string(),
                provider,
                snippet: make_snippet(&body, body_pos, needle),
                kind: "doc",
            });
        }
    }
    Ok(())
}

/// Repos are directories, not documents: match on the repo name only.
fn collect_repos(root: &Path, needle: &str, hits: &mut Vec<SearchHit>) {
    let repos_base = root.join("repos");
    for provider_entry in std::fs::read_dir(&repos_base).into_iter().flatten().filter_map(|e| e.ok()) {
        let provider_path = provider_entry.path();
        if !provider_path.is_dir() {
            continue;
        }
        let provider = provider_path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        // Discover working copies at any depth: flat providers nest one level
        // (`repos/github/<repo>`), Gerrit nests by project path
        // (`repos/gerrit/<owner>/<repo>`).
        for repo_path in crate::providers::git::discover_repos(&provider_path) {
            let name = repo_path
                .strip_prefix(&provider_path)
                .unwrap_or(&repo_path)
                .to_string_lossy()
                .replace('\\', "/");
            if !name.to_lowercase().contains(needle) {
                continue;
            }
            hits.push(SearchHit {
                path: format!("repos/{provider}/{name}"),
                project: None,
                title: name,
                module: "repos".to_string(),
                provider: provider.clone(),
                snippet: String::new(),
                kind: "repo",
            });
        }
    }
}

/// A short excerpt around the first body match (or the document start when the
/// hit was title-only). Whitespace is collapsed so the snippet stays one line.
fn make_snippet(body: &str, pos: Option<usize>, needle: &str) -> String {
    let flat: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return String::new();
    }
    let flat_lower = flat.to_lowercase();
    // Lowercasing can change byte lengths for some characters, so an offset
    // found in `flat_lower` may not be a valid boundary in `flat`.
    let at = pos
        .and(flat_lower.find(needle))
        .filter(|&i| flat.is_char_boundary(i))
        .unwrap_or(0);

    let start = flat[..at].char_indices().rev().nth(40).map(|(i, _)| i).unwrap_or(0);
    let end = flat[at..]
        .char_indices()
        .nth(120)
        .map(|(i, _)| at + i)
        .unwrap_or(flat.len());

    let mut s = String::new();
    if start > 0 {
        s.push('…');
    }
    s.push_str(flat[start..end].trim());
    if end < flat.len() {
        s.push('…');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("banco-test-search-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(dir.join(".banco")).unwrap();
        dir
    }

    fn keys(map: &BTreeMap<String, usize>) -> Vec<&str> {
        map.keys().map(|k| k.as_str()).collect()
    }

    #[test]
    fn counts_list_only_present_modules_and_enabled_local() {
        let dir = tmpdir();
        std::fs::write(dir.join(".banco/config.yml"), "providers:\n  - name: local\n    enabled: false\n").unwrap();
        let counts = search(&dir, "foo", &Filters::default(), Scope::Project).unwrap().counts;
        assert!(counts.modules.is_empty());
        assert!(counts.providers.is_empty());

        // Data left on disk by `local` still shows up.
        std::fs::create_dir_all(dir.join("notes/local")).unwrap();
        let counts = search(&dir, "foo", &Filters::default(), Scope::Project).unwrap().counts;
        assert_eq!(keys(&counts.modules), ["notes"]);
        assert_eq!(keys(&counts.providers), ["local"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn counts_list_local_by_default() {
        let dir = tmpdir();
        for m in MODULES {
            std::fs::create_dir_all(dir.join(m)).unwrap();
        }
        let counts = search(&dir, "", &Filters::default(), Scope::Project).unwrap().counts;
        assert_eq!(keys(&counts.modules), ["notes", "repos", "tasks"]);
        assert_eq!(keys(&counts.providers), ["local"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
