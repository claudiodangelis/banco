use clap::{Parser, Subcommand};
use clap_complete::Shell;

#[derive(Parser)]
#[command(name = "banco", about = "Banco project management tool")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize banco in the current directory
    Init {
        /// Overwrite .banco/BANCO.md in an existing project
        #[arg(long)]
        update: bool,
        /// With --update, also update every sub project below this one
        #[arg(long, short, requires = "update")]
        recursive: bool,
    },
    /// Print the instructions for AI agents working in this project
    AgentGuide,
    /// Create a new item
    New {
        /// What to create: note, task, bookmark, repo, or project (a sub project)
        module: String,
        /// Item name
        #[arg(short = 'n', long)]
        name: Option<String>,
        /// Label in key=value format (repeatable)
        #[arg(short = 'l', long = "label")]
        labels: Vec<String>,
    },
    /// Create or edit a template (interactive)
    Template,
    /// Output a JSON summary of the project state (intended for agents)
    #[command(alias = "ctx")]
    Context {
        /// Pretty-print the JSON output
        #[arg(long)]
        pretty: bool,
        /// Include each sub project's full context, down the whole subtree
        /// (default: direct sub projects by name only)
        #[arg(long, short)]
        recursive: bool,
    },
    /// Manage providers
    Provider {
        #[command(subcommand)]
        action: ProviderAction,
    },
    /// Sync configured providers
    Sync {
        /// Provider name or alias to sync (syncs all if omitted)
        provider: Option<String>,
        /// Limit sync to a specific module: tasks or repos
        #[arg(long, short)]
        module: Option<String>,
        /// Only sync projects whose path matches this regex
        #[arg(long)]
        pattern: Option<String>,
        /// Number of concurrent git clone/fetch operations
        #[arg(long, short)]
        jobs: Option<usize>,
        /// Also sync providers with `enabled: false`
        #[arg(long, short)]
        all: bool,
    },
    /// Generate shell completion scripts
    Completions {
        /// Shell to generate completions for
        shell: Shell,
    },
    /// Search notes, tasks, and repos
    Search {
        /// Text to search for (case-insensitive)
        query: String,
        /// Only search these modules: notes, tasks, repos (comma-separated or repeated)
        #[arg(long, short, value_delimiter = ',')]
        module: Vec<String>,
        /// Only search these providers, by name or alias (comma-separated or repeated)
        #[arg(long, short, value_delimiter = ',')]
        provider: Vec<String>,
        /// Output JSON (intended for agents)
        #[arg(long)]
        json: bool,
        /// Pretty-print the JSON output (implies --json)
        #[arg(long)]
        pretty: bool,
        /// Also search every sub project below this one, down the whole tree
        /// (default: this project only)
        #[arg(long, short)]
        recursive: bool,
    },
    /// Browse bookmarks with a fuzzy finder and open in the default browser
    Browse,
    /// Serve a read-only web interface for the project
    Serve {
        /// Port to bind to
        #[arg(long, default_value_t = 1985)]
        port: u16,
        /// Address to bind to
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        /// Do not open the browser automatically
        #[arg(long)]
        no_open: bool,
    },
    /// Check for extraneous content in the banco directory
    Check,
    /// Report module data no longer backed by the configuration (intended for agents)
    Tidy {
        /// Limit the scan to a single module: repos, tasks, notes, or bookmarks
        #[arg(long)]
        module: Option<String>,
        /// Pretty-print the JSON output
        #[arg(long)]
        pretty: bool,
    },
    /// Manage agent skills
    Skills {
        #[command(subcommand)]
        action: SkillAction,
    },
}

#[derive(Subcommand)]
pub enum ProviderAction {
    /// Add a new provider (interactive)
    Add,
    /// List configured providers
    List,
}

#[derive(Subcommand)]
pub enum SkillAction {
    /// Install bundled skills for an agent (e.g. claude)
    Install {
        /// Target agent the skills are installed for
        agent: String,
    },
    /// List installed and available skills
    List,
}
