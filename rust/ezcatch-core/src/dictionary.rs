mod modules;
use crate::bounded_read;
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, NaiveDate, Utc};
pub use modules::{ModuleIndex, ModuleRule};
use regex::{Regex, RegexBuilder};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::File;
use std::path::Path;
use std::sync::LazyLock;

pub const MAX_DICTIONARY: usize = 4 * 1024 * 1024;
static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema = serde_json::from_str(include_str!("../../../dictionary/schema.json"))
        .expect("el esquema incluido debe ser JSON válido");
    jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .expect("el esquema incluido debe ser válido")
});

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Filename,
    Path,
    Sha256,
    JarMetadata,
    JarContent,
    LogPattern,
    Process,
    Module,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JarField {
    Name,
    Class,
    Package,
    MixinConfig,
    MixinPackage,
    MixinPlugin,
    MixinClass,
    Manifest,
    Resource,
    Entrypoint,
}

impl JarField {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Nombre declarado",
            Self::Class => "Clase Java",
            Self::Package => "Paquete Java",
            Self::MixinConfig => "Configuración de mixins",
            Self::MixinPackage => "Paquete de mixins",
            Self::MixinPlugin => "Plugin de mixins",
            Self::MixinClass => "Clase declarada por un mixin",
            Self::Manifest => "Manifiesto",
            Self::Resource => "Recurso interno",
            Self::Entrypoint => "Entrypoint",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    MinecraftRoot,
    MinecraftMods,
    MinecraftVersions,
    MinecraftConfig,
    MinecraftCache,
    MinecraftLogs,
    Launcher,
    Selected,
    Prefetch,
    Processes,
    UserHome,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    #[default]
    Low,
    Medium,
    High,
    Confirmed,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Baja",
            Self::Medium => "Media",
            Self::High => "Alta",
            Self::Confirmed => "Confirmada",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternType {
    Exact,
    Regex,
    Word,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChildKind {
    File,
    Directory,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RequiredChild {
    pub name: String,
    pub kind: ChildKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogContext {
    FabricModList,
    QuiltModList,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Rule {
    pub id: String,
    pub family: String,
    pub category: Category,
    pub pattern_type: PatternType,
    pub pattern: String,
    pub locations: Vec<Location>,
    pub confidence: Confidence,
    pub description: String,
    pub source_url: String,
    pub verified_at: NaiveDate,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_children: Vec<RequiredChild>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_context: Option<LogContext>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jar_field: Option<JarField>,
}

pub struct CompiledRule {
    pub rule: Rule,
    regex: Option<Regex>,
}

impl CompiledRule {
    pub fn matches(&self, value: &str) -> bool {
        if let Some(regex) = &self.regex {
            return regex.is_match(value);
        }
        if self.rule.category == Category::JarMetadata {
            return self.rule.pattern == value
                || value
                    .strip_prefix("neoforge:")
                    .zip(self.rule.pattern.strip_prefix("forge:"))
                    .is_some_and(|(actual, legacy)| actual == legacy);
        }
        if self.rule.category == Category::JarContent && self.rule.jar_field != Some(JarField::Name)
        {
            return self.rule.pattern == value;
        }
        self.rule.pattern.eq_ignore_ascii_case(value)
            || self
                .rule
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(value))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Coverage {
    pub family: String,
    pub coverage_status: String,
    pub source_url: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct Document {
    #[serde(rename = "schema_version")]
    _schema_version: u32,
    dictionary_version: String,
    published_at: DateTime<Utc>,
    sources: Vec<String>,
    coverage: Vec<Coverage>,
    rules: Vec<Rule>,
    module_detection: Option<modules::ModuleDocument>,
}

pub struct Dictionary {
    pub version: Version,
    pub published_at: DateTime<Utc>,
    pub coverage: Vec<Coverage>,
    pub rules: Vec<CompiledRule>,
    pub modules: ModuleIndex,
}

impl Dictionary {
    pub fn read(path: &Path) -> Result<Self> {
        let file = File::open(path).context("no se pudo abrir el diccionario")?;
        Self::parse(&bounded_read(file, MAX_DICTIONARY)?)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_DICTIONARY,
            "diccionario demasiado grande"
        );
        let value = serde_json::from_slice(bytes).context("JSON de diccionario inválido")?;
        if let Err(error) = SCHEMA.validate(&value) {
            bail!(
                "el diccionario no cumple el esquema en {}",
                error.instance_path
            );
        }
        let document: Document = serde_json::from_slice(bytes)?;
        let version = Version::parse(&document.dictionary_version)
            .context("versión de diccionario inválida")?;
        let mut ids = HashSet::new();
        let mut families = HashSet::new();
        for coverage in &document.coverage {
            ensure!(
                families.insert(coverage.family.to_lowercase()),
                "familia de cobertura duplicada"
            );
            ensure!(
                document.sources.contains(&coverage.source_url),
                "fuente de cobertura ausente"
            );
        }
        let mut rules = Vec::new();
        for rule in document.rules {
            ensure!(ids.insert(rule.id.clone()), "ID duplicado: {}", rule.id);
            ensure!(
                families.contains(&rule.family.to_lowercase()),
                "familia sin ficha: {}",
                rule.family
            );
            ensure!(
                document.sources.contains(&rule.source_url),
                "fuente de regla ausente: {}",
                rule.id
            );
            ensure!(
                rule.verified_at <= document.published_at.date_naive(),
                "fecha posterior a la publicación: {}",
                rule.id
            );
            ensure!(
                rule.aliases.is_empty()
                    || ((matches!(rule.category, Category::Filename | Category::Process)
                        || rule.jar_field == Some(JarField::Name))
                        && matches!(rule.pattern_type, PatternType::Exact)),
                "alias incompatibles con la regla: {}",
                rule.id
            );
            ensure!(
                rule.locations.contains(&Location::Processes)
                    == (rule.category == Category::Process)
                    && (rule.category != Category::Process || rule.locations.len() == 1),
                "ámbito de procesos incompatible: {}",
                rule.id
            );
            ensure!(
                rule.confidence != Confidence::Confirmed || rule.category == Category::Sha256,
                "solo SHA-256 admite identidad confirmada: {}",
                rule.id
            );
            ensure!(
                rule.required_children.is_empty()
                    || (rule.category == Category::Path
                        && matches!(rule.pattern_type, PatternType::Exact)
                        && rule
                            .required_children
                            .iter()
                            .all(|entry| !entry.name.ends_with('.'))),
                "marcadores de carpeta incompatibles: {}",
                rule.id
            );
            ensure!(
                rule.log_context.is_none() || rule.category == Category::LogPattern,
                "contexto de registro incompatible: {}",
                rule.id
            );
            ensure!(
                rule.extensions.is_empty() || rule.category == Category::Filename,
                "extensiones incompatibles con la regla: {}",
                rule.id
            );
            let regex = compile_matcher(&rule)?;
            if rule.enabled {
                rules.push(CompiledRule { rule, regex });
            }
        }
        let modules = ModuleIndex::build(document.module_detection, &mut ids)?;
        Ok(Self {
            modules,
            version,
            published_at: document.published_at,
            coverage: document.coverage,
            rules,
        })
    }

    pub fn usable(&self) -> Result<()> {
        ensure!(
            !self.rules.is_empty() || !self.modules.is_empty(),
            "el diccionario no contiene reglas activas"
        );
        Ok(())
    }
}

fn compile_matcher(rule: &Rule) -> Result<Option<Regex>> {
    let pattern = match rule.pattern_type {
        PatternType::Exact => return Ok(None),
        PatternType::Regex => {
            ensure!(
                rule.pattern.starts_with('^') && rule.pattern.ends_with('$'),
                "ancla ambos extremos de la expresión: {}",
                rule.id
            );
            format!(r"\A(?:{})\z", rule.pattern)
        }
        PatternType::Word => {
            ensure!(
                rule.confidence == Confidence::Low
                    && (rule.jar_field == Some(JarField::Name)
                        || rule.category == Category::Filename && !rule.extensions.is_empty()
                        || rule.category == Category::LogPattern && rule.log_context.is_some()),
                "una palabra requiere confianza baja y un nombre con extensión o una lista de mods reconocida o el nombre declarado de un JAR: {}",
                rule.id
            );
            ensure!(
                (4..=80).contains(&rule.pattern.chars().count())
                    && rule.pattern.starts_with(char::is_alphanumeric)
                    && rule.pattern.ends_with(char::is_alphanumeric)
                    && rule.pattern.chars().any(char::is_alphabetic)
                    && rule.pattern.chars().all(|character| {
                        character.is_alphanumeric() || matches!(character, ' ' | '-' | '_' | '.')
                    }),
                "se requiere una palabra o frase literal de 4 a 80 caracteres: {}",
                rule.id
            );
            format!(
                r"(?i)(?:^|[^\p{{L}}\p{{N}}\p{{M}}]){}(?:$|[^\p{{L}}\p{{N}}\p{{M}}])",
                regex::escape(&rule.pattern)
            )
        }
    };
    let regex = RegexBuilder::new(&pattern)
        .size_limit(128 * 1024)
        .dfa_size_limit(128 * 1024)
        .nest_limit(24)
        .build()
        .with_context(|| format!("expresión inválida: {}", rule.id))?;
    ensure!(
        !regex.is_match(""),
        "expresión que acepta texto vacío: {}",
        rule.id
    );
    Ok(Some(regex))
}
