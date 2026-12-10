use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
pub struct BrowseConfig {
    pub command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

#[derive(Deserialize, Serialize, Default)]
pub struct ProjectConfig {
    #[serde(default)]
    pub providers: Vec<ProviderEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browse: Option<BrowseConfig>,
}

fn default_true() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Deserialize, Serialize, Clone)]
pub struct ProviderEntry {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Modules to turn off for this provider without removing its config.
    /// Omitted (empty) means every module the provider implements is on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_modules: Vec<String>,
    #[serde(default)]
    pub config: HashMap<String, serde_yaml::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browse: Option<BrowseConfig>,
}

fn expand_env(s: &str) -> String {
    if let Some(var) = s.strip_prefix("${").and_then(|s| s.strip_suffix('}')) {
        std::env::var(var).unwrap_or_else(|_| s.to_string())
    } else if let Some(var) = s.strip_prefix('$') {
        std::env::var(var).unwrap_or_else(|_| s.to_string())
    } else {
        s.to_string()
    }
}

impl ProviderEntry {
    pub fn display_name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.name)
    }

    pub fn get_str(&self, key: &str) -> Option<String> {
        self.config.get(key).and_then(|v| v.as_str()).map(expand_env)
    }

    /// Whether the named module is active for this provider — true unless the
    /// module appears in `disabled_modules`.
    pub fn is_module_enabled(&self, module: &str) -> bool {
        !self.disabled_modules.iter().any(|m| m == module)
    }

    /// A boolean flag, defaulting to `false` when unset. Accepts a real YAML
    /// bool or a `$VAR`-interpolated string parsed case-insensitively.
    pub fn get_bool(&self, key: &str) -> bool {
        match self.config.get(key) {
            Some(serde_yaml::Value::Bool(b)) => *b,
            Some(serde_yaml::Value::String(s)) => expand_env(s).trim().eq_ignore_ascii_case("true"),
            _ => false,
        }
    }

    pub fn get_list(&self, key: &str) -> Vec<String> {
        self.config
            .get(key)
            .and_then(|v| v.as_sequence())
            .map(|seq| {
                seq.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn config_path(root: &Path) -> PathBuf {
    root.join(".banco/config.yml")
}

pub fn load(root: &Path) -> anyhow::Result<ProjectConfig> {
    let path = config_path(root);
    if !path.exists() {
        return Ok(ProjectConfig::default());
    }
    let content = std::fs::read_to_string(&path)?;
    let config: ProjectConfig = serde_yaml::from_str(&content)
        .with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(config)
}

pub fn save(root: &Path, config: &ProjectConfig) -> anyhow::Result<()> {
    let path = config_path(root);
    std::fs::create_dir_all(path.parent().unwrap())?;
    let content = serde_yaml::to_string(config)?;
    std::fs::write(&path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("banco-test-config-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn entry(name: &str, enabled: bool) -> ProviderEntry {
        ProviderEntry {
            name: name.to_string(),
            alias: None,
            enabled,
            disabled_modules: Vec::new(),
            config: HashMap::new(),
            browse: None,
        }
    }

    #[test]
    fn enabled_round_trips_through_save_and_load() {
        let dir = tmpdir();
        let config = ProjectConfig {
            providers: vec![entry("local", true), entry("github", false)],
            browse: None,
        };
        save(&dir, &config).unwrap();

        let content = std::fs::read_to_string(config_path(&dir)).unwrap();
        assert_eq!(content.matches("enabled:").count(), 1, "only the disabled entry writes the field:\n{content}");
        assert!(content.contains("enabled: false"));

        let loaded = load(&dir).unwrap();
        assert!(loaded.providers[0].enabled);
        assert!(!loaded.providers[1].enabled);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
