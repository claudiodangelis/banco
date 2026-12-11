mod cli;
mod config;
mod context;
mod module;
mod projects;
mod provider;
mod providers;
mod search;
mod serve;
mod skills;
mod state;
mod sync_state;
mod template;
mod tidy;
mod tui;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Context;
use dialoguer::theme::ColorfulTheme;
use clap::Parser;

use clap::CommandFactory;
use clap_complete::generate;

use cli::{Cli, Commands, ProviderAction, SkillAction};
use dialoguer::FuzzySelect;
use module::BrowseItem;
use context::{ContextOutput, ProjectContext, ProviderContext};
use provider::{Provider, SyncOpts};
use providers::local::{CheckFindings, LocalProvider};
use providers::gerrit::GerritProvider;
use providers::github::GitHubProvider;
use providers::gitlab::GitLabProvider;
use providers::jira::JiraProvider;

fn parse_labels(raw: &[String]) -> anyhow::Result<HashMap<String, String>> {
    raw.iter()
        .map(|p| {
            p.split_once('=')
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .ok_or_else(|| anyhow::anyhow!("invalid label '{}': expected key=value", p))
        })
        .collect()
}

/// Set up a new banco project in `root`, which must exist and be empty:
/// `.banco/` with a default config, the local modules, `misc/`, and the agent
/// files. Shared by `banco init` and `banco new project`.
fn init_project(root: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(root.join(".banco"))?;
    config::save(root, &config::ProjectConfig {
        providers: vec![config::ProviderEntry {
            name: "local".to_string(),
            alias: None,
            enabled: true,
            disabled_modules: Vec::new(),
            config: std::collections::HashMap::new(),
            browse: None,
        }],
        browse: None,
    })?;
    let local = local_provider(root);
    local.init(root)?;
    std::fs::create_dir_all(root.join("misc"))?;
    write_agent_files(root)
}

/// `banco new project`: create `projects/<name>/` and set it up as a full
/// banco project. The parent's agent guide picks up the sub-projects section
/// on its own, since `banco agent-guide` checks for `projects/` when it runs.
fn new_project(root: &Path, name: &str) -> anyhow::Result<std::path::PathBuf> {
    if !root.join(".banco").is_dir() {
        anyhow::bail!("not a banco project; run `banco init` first");
    }
    projects::validate_name(name)?;
    let base = root.join(projects::DIR);
    let first = !base.exists();
    let dir = base.join(name);
    if dir.exists() {
        anyhow::bail!("'{}/{name}' already exists", projects::DIR);
    }
    std::fs::create_dir_all(&dir)?;
    if let Err(e) = init_project(&dir) {
        // Don't leave a half-initialized project behind; `dir` was just created.
        let _ = std::fs::remove_dir_all(&dir);
        if first {
            let _ = std::fs::remove_dir(&base);
        }
        return Err(e);
    }
    Ok(dir)
}

/// The full agent guide printed by `banco agent-guide`, built for `root` at run
/// time: the directory structure follows the project's enabled local modules,
/// and the sub-projects section appears only when `projects/` exists.
fn agent_guide(root: &Path) -> String {
    let descriptions = local_provider(root).module_descriptions();
    let sub_projects = if root.join(projects::DIR).is_dir() {
        include_str!("banco_sub_projects.md")
    } else {
        ""
    };
    include_str!("agent_guide.md")
        .replace("{SUB_PROJECTS}", sub_projects)
        .replace("{DIRECTORY_STRUCTURE}", &descriptions.join("\n\n"))
}

/// Write the agent files: `.banco/BANCO.md` is the short, static pointer to
/// `banco agent-guide` and is always overwritten; `AGENTS.md` and `CLAUDE.md`
/// are only created when missing, since users edit them.
fn write_agent_files(root: &Path) -> anyhow::Result<()> {
    std::fs::write(root.join(".banco/BANCO.md"), include_str!("banco_short.md"))?;
    let agents_path = root.join("AGENTS.md");
    if !agents_path.exists() {
        std::fs::write(&agents_path, "@.banco/BANCO.md\n")?;
    }
    let claude_path = root.join("CLAUDE.md");
    if !claude_path.exists() {
        std::fs::write(&claude_path, "@AGENTS.md\n")?;
    }
    Ok(())
}

pub(crate) fn open_browser(url: &str, browse: Option<&config::BrowseConfig>) -> anyhow::Result<()> {
    if let Some(cfg) = browse {
        std::process::Command::new(&cfg.command)
            .args(&cfg.args)
            .arg(url)
            .spawn()
            .with_context(|| format!("failed to launch browser '{}'", cfg.command))?;
        return Ok(());
    }
    if let Ok(browser) = std::env::var("BROWSER") {
        std::process::Command::new(&browser)
            .arg(url)
            .spawn()
            .with_context(|| format!("failed to launch browser '{}'", browser))?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(url).spawn().context("failed to open browser")?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(url).spawn().context("failed to open browser")?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("cmd").args(["/c", "start", url]).spawn().context("failed to open browser")?;
    Ok(())
}


fn print_check_findings(root: &Path, findings: &CheckFindings) {
    for path in &findings.extraneous_dirs {
        let rel = path.strip_prefix(root).unwrap_or(path);
        eprintln!("extraneous directory: {}/", rel.display());
    }
    for path in &findings.extraneous_module_paths {
        let rel = path.strip_prefix(root).unwrap_or(path);
        let suffix = if path.is_dir() { "/" } else { "" };
        eprintln!("extraneous path: {}{}", rel.display(), suffix);
    }
    for path in &findings.invalid_projects {
        let rel = path.strip_prefix(root).unwrap_or(path);
        eprintln!("not a banco project: {}", rel.display());
    }
}

/// The modules a provider kind implements, before `disabled_modules` applies.
pub(crate) fn provider_kind_modules(kind: &str) -> Vec<&'static str> {
    match kind {
        "local"  => LocalProvider::available_modules(),
        "github" => GitHubProvider::available_modules(),
        "gitlab" => GitLabProvider::available_modules(),
        "gerrit" => GerritProvider::available_modules(),
        "jira"   => JiraProvider::available_modules(),
        _        => vec![],
    }
}

fn check_config(root: &Path) -> anyhow::Result<Vec<String>> {
    let project_config = config::load(root)?;
    let mut issues = Vec::new();

    for entry in &project_config.providers {
        let modules = provider_kind_modules(&entry.name);

        let label = match &entry.alias {
            Some(alias) => format!("provider '{}' (alias '{}')", entry.name, alias),
            None        => format!("provider '{}'", entry.name),
        };

        let schema = match entry.name.as_str() {
            "local"  => LocalProvider::available_config_schema(),
            "github" => GitHubProvider::available_config_schema(),
            "gitlab" => GitLabProvider::available_config_schema(),
            "gerrit" => GerritProvider::available_config_schema(),
            "jira"   => JiraProvider::available_config_schema(),
            // Unknown provider name: can't validate its modules or config.
            _        => {
                issues.push(format!("{label}: unknown provider '{}'", entry.name));
                continue;
            }
        };

        let mut entry_issues = Vec::new();

        let known_modules: std::collections::HashSet<&str> = modules.iter().copied().collect();
        for module in &entry.disabled_modules {
            if !known_modules.contains(module.as_str()) {
                entry_issues.push(format!("{label}: unknown module '{module}' in disabled_modules"));
            }
        }

        let known: std::collections::HashSet<&str> = schema.iter().map(|p| p.name).collect();
        for key in entry.config.keys() {
            if !known.contains(key.as_str()) {
                entry_issues.push(format!("{label}: unknown parameter '{key}'"));
            }
        }
        for param in &schema {
            if param.required && !entry.config.contains_key(param.name) {
                entry_issues.push(format!("{label}: missing required parameter '{}'", param.name));
            }
        }

        entry_issues.sort();
        issues.extend(entry_issues);
    }

    Ok(issues)
}

const AVAILABLE_PROVIDERS: &[&str] = &["github", "gitlab", "gerrit", "jira"];

pub(crate) fn provider_add(root: &Path) -> anyhow::Result<()> {
    let theme = ColorfulTheme::default();

    let idx = dialoguer::Select::with_theme(&theme)
        .with_prompt("Provider")
        .items(AVAILABLE_PROVIDERS)
        .default(0)
        .interact()?;
    let name = AVAILABLE_PROVIDERS[idx];

    let project_config = config::load(root)?;
    let alias_required = project_config.providers.iter().any(|p| p.name == name);

    let alias_input: String = if alias_required {
        dialoguer::Input::with_theme(&theme)
            .with_prompt("Alias (required: a provider of this kind already exists)")
            .allow_empty(false)
            .interact_text()?
    } else {
        dialoguer::Input::with_theme(&theme)
            .with_prompt("Alias (leave blank if not needed)")
            .allow_empty(true)
            .interact_text()?
    };
    let alias = if alias_input.trim().is_empty() {
        None
    } else {
        Some(alias_input.trim().to_string())
    };

    let schema = match name {
        "github" => GitHubProvider::available_config_schema(),
        "gitlab" => GitLabProvider::available_config_schema(),
        "gerrit" => GerritProvider::available_config_schema(),
        "jira"   => JiraProvider::available_config_schema(),
        _ => vec![],
    };

    let mut cfg_map: std::collections::HashMap<String, serde_yaml::Value> =
        std::collections::HashMap::new();

    for param in &schema {
        let prompt = if param.required {
            format!("{} ({})", param.name, param.description)
        } else {
            format!("{} ({}) [optional]", param.name, param.description)
        };

        match param.kind {
            provider::ConfigParamKind::String => {
                let value: String = dialoguer::Input::with_theme(&theme)
                    .with_prompt(&prompt)
                    .allow_empty(!param.required)
                    .interact_text()?;
                if !value.is_empty() {
                    cfg_map.insert(param.name.to_string(), serde_yaml::Value::String(value));
                }
            }
            provider::ConfigParamKind::List => {
                println!("{} (enter one per line, empty line to finish):", prompt);
                let mut items = Vec::new();
                loop {
                    let item: String = dialoguer::Input::with_theme(&theme)
                        .with_prompt("  >")
                        .allow_empty(true)
                        .interact_text()?;
                    if item.trim().is_empty() {
                        break;
                    }
                    items.push(serde_yaml::Value::String(item.trim().to_string()));
                }
                if !items.is_empty() {
                    cfg_map.insert(param.name.to_string(), serde_yaml::Value::Sequence(items));
                }
            }
            provider::ConfigParamKind::Bool => {
                let value = dialoguer::Confirm::with_theme(&theme)
                    .with_prompt(&prompt)
                    .default(false)
                    .interact()?;
                if value {
                    cfg_map.insert(param.name.to_string(), serde_yaml::Value::Bool(true));
                }
            }
        }
    }

    let modules = match name {
        "github" => GitHubProvider::available_modules(),
        "gitlab" => GitLabProvider::available_modules(),
        "gerrit" => GerritProvider::available_modules(),
        "jira"   => JiraProvider::available_modules(),
        _ => vec![],
    };
    let disabled_modules: Vec<String> = if modules.len() > 1 {
        let selected = dialoguer::MultiSelect::with_theme(&theme)
            .with_prompt("Modules to disable (space to toggle, enter to confirm; leave all unchecked to keep every module)")
            .items(&modules)
            .interact()?;
        selected.into_iter().map(|i| modules[i].to_string()).collect()
    } else {
        Vec::new()
    };

    let entry = config::ProviderEntry {
        name: name.to_string(),
        alias,
        enabled: true,
        disabled_modules,
        config: cfg_map,
        browse: None,
    };

    let mut project_config = project_config;
    project_config.providers.push(entry);
    config::save(root, &project_config)?;

    println!("Provider '{}' added.", name);
    Ok(())
}

fn provider_list(root: &Path) -> anyhow::Result<()> {
    let project_config = config::load(root)?;
    if project_config.providers.is_empty() {
        println!("No providers configured.");
        return Ok(());
    }
    for p in &project_config.providers {
        println!("{}", p.display_name());
    }
    Ok(())
}

/// Build the local provider honoring its config, falling back to all modules
/// enabled when there's no config or no local entry. A local entry with
/// `enabled: false` is treated as "every module disabled" — the modules still
/// own their directories (so `check` won't flag them) but are skipped for
/// init/context/browse and refused by `find_module`. Unlike a remote provider,
/// where `enabled: false` only pauses syncing.
fn local_provider(root: &Path) -> LocalProvider {
    let entry = config::load(root)
        .ok()
        .and_then(|c| c.providers.into_iter().find(|e| e.name == "local"));
    let disabled = match entry {
        Some(e) if !e.enabled => {
            LocalProvider::available_modules().iter().map(|m| m.to_string()).collect()
        }
        Some(e) => e.disabled_modules,
        None => Vec::new(),
    };
    LocalProvider::with_disabled(disabled)
}

/// Context of `root`, listing its direct sub projects by name only.
pub(crate) fn build_context(root: &Path) -> anyhow::Result<ContextOutput> {
    build_context_with(root, false)
}

/// Context of `root`. With `recursive`, each sub project carries its own full
/// context, built the same way, down the whole subtree.
pub(crate) fn build_context_with(root: &Path, recursive: bool) -> anyhow::Result<ContextOutput> {
    build_context_in(root, recursive, &mut projects::Visited::new(root))
}

fn build_context_in(root: &Path, recursive: bool, visited: &mut projects::Visited) -> anyhow::Result<ContextOutput> {
    let local = local_provider(root);
    let project = root.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let mut providers = Vec::new();
    // A fully-disabled local provider produces no modules; omit it entirely
    // rather than listing an empty shell.
    let local_modules = local.context(root)?;
    if !local_modules.is_empty() {
        providers.push(ProviderContext {
            name: local.name().to_string(),
            modules: local_modules,
        });
    }
    for p in remote_providers(root)? {
        providers.push(ProviderContext {
            name: p.name().to_string(),
            modules: p.context(root)?,
        });
    }
    let mut projects = Vec::new();
    for c in projects::children(root) {
        if !recursive {
            projects.push(ProjectContext::Name { project: c.name });
        } else if visited.first_visit(&c.path) {
            let ctx = build_context_in(&c.path, true, visited)
                .with_context(|| format!("sub project '{}'", c.path.display()))?;
            projects.push(ProjectContext::Full(ctx));
        }
    }
    Ok(ContextOutput { project, providers, projects })
}

/// Every configured remote provider, paused ones (`enabled: false`) included:
/// pausing only skips a provider on a bare `banco sync`, its data stays in use.
fn remote_providers(root: &Path) -> anyhow::Result<Vec<Box<dyn Provider>>> {
    let project_config = config::load(root)?;
    let mut providers: Vec<Box<dyn Provider>> = Vec::new();
    for entry in project_config.providers {
        match entry.name.as_str() {
            "github" => providers.push(Box::new(GitHubProvider::new(entry))),
            "gitlab" => providers.push(Box::new(GitLabProvider::new(entry))),
            "gerrit" => providers.push(Box::new(GerritProvider::new(entry))),
            "jira"   => providers.push(Box::new(JiraProvider::new(entry))),
            _ => {}
        }
    }
    Ok(providers)
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let root = std::env::current_dir().context("failed to get current directory")?;
    let local = local_provider(&root);

    let Some(command) = cli.command else {
        return tui::dashboard(&root, build_context(&root)?);
    };

    match command {
        Commands::Init { update, recursive } => {
            let banco_dir = root.join(".banco");
            if update {
                if !banco_dir.exists() {
                    anyhow::bail!("not a banco project; run `banco init` first");
                }
                write_agent_files(&root)?;
                println!("Updated .banco/BANCO.md");
                if recursive {
                    // Refresh every sub project below, even if one fails.
                    let mut failed = 0;
                    for (rel, dir) in projects::descendants(&root, true) {
                        let shown = dir.strip_prefix(&root).unwrap_or(&dir).join(".banco/BANCO.md");
                        match write_agent_files(&dir) {
                            Ok(()) => println!("Updated {}", shown.display()),
                            Err(e) => {
                                failed += 1;
                                eprintln!("Failed to update sub project '{rel}': {e:#}");
                            }
                        }
                    }
                    if failed > 0 {
                        anyhow::bail!("{failed} sub project(s) could not be updated");
                    }
                }
            } else {
                let is_empty = std::fs::read_dir(&root)?.next().is_none();
                if !is_empty {
                    anyhow::bail!("directory is not empty");
                }
                init_project(&root)?;
                println!("Initialized banco in {}", root.display());
            }
        }
        Commands::New { module, name, labels } if module == "project" => {
            if !labels.is_empty() {
                anyhow::bail!("projects take no labels");
            }
            let name = match name {
                Some(n) => n,
                None => dialoguer::Input::<String>::with_theme(&ColorfulTheme::default())
                    .with_prompt("Project name")
                    .interact_text()?,
            };
            let dir = new_project(&root, &name)?;
            let rel = dir.strip_prefix(&root).unwrap_or(&dir);
            println!("Created project '{}': {}", name, rel.display());
        }
        Commands::New { module, name, labels } => {
            let m = local.find_module(&module).ok_or_else(|| {
                let mut available = local.enabled_cli_names();
                if available.is_empty() {
                    anyhow::anyhow!("no modules are enabled for the local provider")
                } else {
                    available.push("project".to_string());
                    anyhow::anyhow!("unknown module '{}'; available: {}", module, available.join(", "))
                }
            })?;

            let tui_mode = name.is_none() && labels.is_empty();
            let (item_name, item_params) = if tui_mode {
                tui::prompt(&m.labels())?
            } else {
                let n = name.ok_or_else(|| anyhow::anyhow!("-n/--name is required"))?;
                (n, parse_labels(&labels)?)
            };

            let path = m.create(&root, &item_name, &item_params)?;
            let rel = path.strip_prefix(&root).unwrap_or(&path);
            println!("Created {} '{}': {}", module, item_name, rel.display());

            if tui_mode {
                if let Ok(editor) = std::env::var("EDITOR") {
                    if path.is_file() && tui::confirm_open(&editor)? {
                        std::process::Command::new(&editor)
                            .arg(&path)
                            .status()
                            .with_context(|| format!("failed to launch editor '{}'", editor))?;
                    }
                }
            }
        }
        Commands::Template => {
            let paths = local.all_template_paths(&root);
            if paths.is_empty() {
                anyhow::bail!("no modules found; run `banco init` first");
            }
            let idx = dialoguer::Select::with_theme(&ColorfulTheme::default())
                .with_prompt("Select path")
                .items(&paths)
                .default(0)
                .interact()?;
            let selected = &paths[idx];
            let template_path = root.join(".banco/templates").join(selected).join("TEMPLATE.md");
            std::fs::create_dir_all(template_path.parent().unwrap())?;
            if !template_path.exists() {
                std::fs::write(&template_path, "")?;
            }
            let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
            std::process::Command::new(&editor)
                .arg(&template_path)
                .status()
                .with_context(|| format!("failed to launch editor '{}'", editor))?;
        }
        Commands::AgentGuide => {
            if !root.join(".banco").is_dir() {
                anyhow::bail!("not a banco project; run `banco init` first");
            }
            print!("{}", agent_guide(&root));
        }
        Commands::Context { pretty, recursive } => {
            let output = build_context_with(&root, recursive)?;
            let json = if pretty {
                serde_json::to_string_pretty(&output)?
            } else {
                serde_json::to_string(&output)?
            };
            println!("{}", json);
        }
        Commands::Sync { provider, module, pattern, jobs, all } => {
            let providers = remote_providers(&root)?;
            // No remote providers is a valid setup (e.g. a project holding only
            // sub projects): nothing to do. Naming one still fails below.
            if providers.is_empty() && provider.is_none() {
                println!("Nothing to sync: no remote providers configured (add one with `banco provider add`)");
                return Ok(());
            }
            let paused: HashSet<String> = config::load(&root)?
                .providers
                .iter()
                .filter(|e| !e.enabled)
                .map(|e| e.display_name().to_string())
                .collect();
            let to_sync: Vec<&dyn Provider> = match &provider {
                Some(name) => providers.iter().filter(|p| p.name() == name.as_str()).map(|p| p.as_ref()).collect(),
                None => providers
                    .iter()
                    .filter(|p| {
                        let skip = !all && paused.contains(p.name());
                        if skip {
                            println!("Skipping {} (paused; use --all to include it)", p.name());
                        }
                        !skip
                    })
                    .map(|p| p.as_ref())
                    .collect(),
            };
            if to_sync.is_empty() && provider.is_none() {
                return Ok(());
            }
            if to_sync.is_empty() {
                anyhow::bail!("no provider named '{}'", provider.unwrap());
            }
            if let Some(ref m) = module {
                if m != "tasks" && m != "repos" {
                    anyhow::bail!("--module must be 'tasks' or 'repos'");
                }
            }
            let jobs = jobs.unwrap_or(providers::git::DEFAULT_SYNC_JOBS).max(1);
            let opts = SyncOpts { module, pattern, jobs };
            sync_state::ensure_dir(&root)?;
            for p in to_sync {
                println!("Syncing {}...", p.name());
                p.sync(&root, &opts)?;
            }
        }
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            let bin_name = cmd.get_name().to_string();
            generate(shell, &mut cmd, bin_name, &mut std::io::stdout());
        }
        Commands::Browse => {
            let theme = ColorfulTheme::default();
            let project_config = config::load(&root)?;

            let provider_browse: HashMap<String, config::BrowseConfig> = project_config.providers.iter()
                .filter_map(|e| e.browse.clone().map(|b| (e.display_name().to_string(), b)))
                .collect();

            let mut all: Vec<(String, Vec<(String, Vec<BrowseItem>)>)> = Vec::new();

            let local_modules = local.browse_modules(&root)?;
            if !local_modules.is_empty() {
                all.push(("local".to_string(), local_modules));
            }
            for p in remote_providers(&root)? {
                let modules = p.browse_modules(&root)?;
                if !modules.is_empty() {
                    all.push((p.name().to_string(), modules));
                }
            }

            if all.is_empty() {
                anyhow::bail!("no browseable items found");
            }

            let provider_idx = if all.len() > 1 {
                let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
                FuzzySelect::with_theme(&theme)
                    .with_prompt("Provider")
                    .items(&names)
                    .default(0)
                    .interact()?
            } else {
                0
            };

            let modules = &all[provider_idx].1;

            let module_idx = if modules.len() > 1 {
                let names: Vec<&str> = modules.iter().map(|(n, _)| n.as_str()).collect();
                FuzzySelect::with_theme(&theme)
                    .with_prompt("Module")
                    .items(&names)
                    .default(0)
                    .interact()?
            } else {
                0
            };

            let items = &modules[module_idx].1;

            let item_prompt = format!("{} item", all[provider_idx].0);
            let item_idx = FuzzySelect::with_theme(&theme)
                .with_prompt(&item_prompt)
                .items(&items.iter().map(|i| i.display.as_str()).collect::<Vec<_>>())
                .default(0)
                .interact()?;

            let item = &items[item_idx];

            let url = if item.pages.len() == 1 {
                &item.pages[0].1
            } else {
                let page_names: Vec<&str> = item.pages.iter().map(|(n, _)| n.as_str()).collect();
                let page_idx = FuzzySelect::with_theme(&theme)
                    .with_prompt("Page")
                    .items(&page_names)
                    .default(0)
                    .interact()?;
                &item.pages[page_idx].1
            };

            let selected_provider = &all[provider_idx].0;
            let browse_config = provider_browse.get(selected_provider)
                .or(project_config.browse.as_ref());
            open_browser(url, browse_config)?;
        }
        Commands::Search { query, module, provider, json, pretty, recursive } => {
            let filters = search::Filters { modules: module, providers: provider };
            let scope = if recursive { search::Scope::Tree } else { search::Scope::Project };
            search::validate(&root, &filters, scope)?;
            let result = search::search(&root, &query, &filters, scope)?;
            if pretty {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else if json {
                println!("{}", serde_json::to_string(&result)?);
            } else if result.hits.is_empty() {
                println!("No matches.");
            } else {
                for h in &result.hits {
                    let project = h.project.as_ref().map(|p| format!("[{p}] ")).unwrap_or_default();
                    println!("{project}{} · {}  {}  {}", h.provider, h.module, h.title, h.path);
                    if !h.snippet.is_empty() {
                        println!("    {}", h.snippet);
                    }
                }
            }
        }
        Commands::Serve { port, bind, no_open } => {
            serve::serve(&root, &bind, port, !no_open)?;
        }
        Commands::Provider { action } => match action {
            ProviderAction::Add => {
                provider_add(&root)?;
            }
            ProviderAction::List => {
                provider_list(&root)?;
            }
        },
        Commands::Check => {
            let findings = local.check(&root)?;
            let config_issues = check_config(&root)?;
            let clean = findings.is_clean() && config_issues.is_empty();
            if clean {
                println!("No issues found.");
            } else {
                print_check_findings(&root, &findings);
                for issue in &config_issues {
                    eprintln!("config: {issue}");
                }
                std::process::exit(1);
            }
        }
        Commands::Tidy { module, pretty } => {
            if let Some(ref m) = module {
                if !matches!(m.as_str(), "repos" | "tasks" | "notes" | "bookmarks") {
                    anyhow::bail!("--module must be one of: repos, tasks, notes, bookmarks");
                }
            }
            let report = tidy::report(&root, module.as_deref())?;
            let json = if pretty {
                serde_json::to_string_pretty(&report)?
            } else {
                serde_json::to_string(&report)?
            };
            println!("{}", json);
        }
        Commands::Skills { action } => match action {
            SkillAction::Install { agent } => {
                let installed = skills::install(&root, &agent)?;
                let dir = skills::skills_dir(&agent).unwrap();
                for name in &installed {
                    println!("Installed skill '{}' to {}/{}", name, dir, name);
                }
            }
            SkillAction::List => {
                let agent = "claude";
                let installed = skills::installed(&root, agent);
                println!("Installed ({}):", agent);
                if installed.is_empty() {
                    println!("  (none)");
                } else {
                    for name in &installed {
                        println!("  {name}");
                    }
                }
                let available: Vec<&str> = skills::BUNDLED
                    .iter()
                    .map(|s| s.name)
                    .filter(|n| !installed.iter().any(|i| i == n))
                    .collect();
                println!("Available to install:");
                if available.is_empty() {
                    println!("  (none)");
                } else {
                    for name in &available {
                        println!("  {name}");
                    }
                }
            }
        },
    }

    Ok(())
}

fn main() {
    ctrlc::set_handler(|| {
        eprint!("\x1b[?25h");
        std::process::exit(130);
    })
    .expect("failed to set Ctrl-C handler");

    if let Err(e) = run() {
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::Interrupted {
                eprint!("\x1b[?25h");
                std::process::exit(130);
            }
        }
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
