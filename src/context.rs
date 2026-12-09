use serde::Serialize;

#[derive(Serialize)]
pub struct ContextOutput {
    pub project: String,
    pub providers: Vec<ProviderContext>,
    /// Direct sub projects. Omitted when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<ProjectContext>,
}

/// A sub project in `context` output: just its name by default, or its full
/// context (the same structure, nested) with `--recursive`.
#[derive(Serialize)]
#[serde(untagged)]
pub enum ProjectContext {
    Name { project: String },
    Full(ContextOutput),
}

#[derive(Serialize)]
pub struct ProviderContext {
    pub name: String,
    pub modules: Vec<ModuleContext>,
}

#[derive(Serialize)]
pub struct ModuleContext {
    pub name: String,
    pub labels: Vec<Label>,
    pub items: Vec<serde_json::Value>,
}

#[derive(Serialize)]
pub struct Label {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
}
