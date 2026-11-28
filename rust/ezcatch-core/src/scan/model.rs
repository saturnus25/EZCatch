use super::{Instance, ModuleEvidence, ModuleStats};
use crate::dictionary::{Category, CompiledRule, Confidence, JarField, Location, PatternType};
use crate::dictionary_store::DictionaryInfo;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf};

pub(super) const LOG_LIMITATION: &str =
    "El registro conserva un rastro. No acredita carga ni actividad en partida.";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Basic,
    Moderate,
    Deep,
}

impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "Básico",
            Self::Moderate => "Moderado",
            Self::Deep => "Profundo",
        }
    }

    pub(super) fn limits(self) -> Limits {
        match self {
            Self::Basic => Limits {
                depth: 4,
                entries: 6000,
                seconds: 30,
            },
            Self::Moderate => Limits {
                depth: 6,
                entries: 18000,
                seconds: 90,
            },
            Self::Deep => Limits {
                depth: 12,
                entries: 40000,
                seconds: 180,
            },
        }
    }
}

pub struct Options {
    pub profile: Profile,
    pub roots: Vec<PathBuf>,
    pub discover: bool,
    pub active_instances: bool,
    pub read_class_logs: bool,
    pub inspect_jvm: bool,
}

pub(super) struct Limits {
    pub(super) depth: usize,
    pub(super) entries: usize,
    pub(super) seconds: u64,
}

#[derive(Serialize)]
pub struct Progress {
    pub phase: &'static str,
    pub workers: usize,
    pub entries: usize,
    pub files: usize,
    pub findings: usize,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Artifact {
    File,
    Directory,
    Process,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Disk,
    Historical,
    ActiveStartup,
    VerifiedLoaded,
    JvmSnapshot,
    VisibleProcess,
}

impl EvidenceStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Disk => "Cliente encontrado en disco",
            Self::Historical => "Rastro histórico",
            Self::ActiveStartup => "Mod declarado en el arranque activo",
            Self::VerifiedLoaded => "Evento de carga de clase registrado",
            Self::JvmSnapshot => "Clase observada en la JVM mediante jcmd",
            Self::VisibleProcess => "Proceso visible",
        }
    }
}

#[derive(Serialize)]
pub struct Evidence {
    pub rule_id: String,
    pub family: String,
    pub category: Category,
    pub pattern_type: PatternType,
    pub confidence: Confidence,
    pub source_url: String,
    pub description: String,
    pub criterion: String,
    pub observed: String,
    pub line: Option<usize>,
    pub log_time: Option<String>,
    pub sha256: Option<String>,
    pub status: EvidenceStatus,
    pub instance_pid: Option<u32>,
    pub jar_field: Option<JarField>,
    pub jar_entry: Option<String>,
    pub archive_member: Option<String>,
    pub limitation: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<ModuleEvidence>,
}

#[derive(Serialize)]
pub struct Finding {
    pub id: String,
    pub path: Option<PathBuf>,
    pub name: String,
    pub artifact: Artifact,
    pub confidence: Confidence,
    pub modified_at: Option<DateTime<Utc>>,
    pub evidence: Vec<Evidence>,
    pub instance_pids: Vec<u32>,
}

#[derive(Serialize)]
pub struct Warning {
    pub path: Option<PathBuf>,
    pub code: &'static str,
    pub message: String,
}

#[derive(Default, Serialize)]
pub struct RuleStats {
    pub checks: usize,
    pub matches: usize,
}

#[derive(Serialize)]
pub struct ScanResult {
    pub schema_version: u32,
    pub app_version: &'static str,
    pub profile: Profile,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub dictionary: DictionaryInfo,
    pub roots: Vec<PathBuf>,
    pub detected_locations: bool,
    pub workers: usize,
    pub entries: usize,
    pub files: usize,
    pub processes: usize,
    pub runtime_checked: bool,
    pub effective_load_verification: &'static str,
    pub jcmd_requested: bool,
    pub class_logs_requested: bool,
    pub instances: Vec<Instance>,
    pub cancelled: bool,
    pub incomplete: bool,
    pub warning_count: usize,
    pub warnings: Vec<Warning>,
    pub rule_stats: BTreeMap<String, RuleStats>,
    pub module_stats: ModuleStats,
    pub findings: Vec<Finding>,
}

pub(super) fn from_rule(
    rule: &CompiledRule,
    observed: String,
    line: Option<usize>,
    log_time: Option<String>,
) -> Evidence {
    let rule = &rule.rule;
    let confidence = match rule.category {
        Category::Sha256 => rule.confidence,
        Category::JarContent
            if matches!(
                rule.jar_field,
                Some(JarField::Name | JarField::Package | JarField::Manifest | JarField::Resource)
            ) =>
        {
            Confidence::Low
        }
        _ => rule.confidence.min(Confidence::Medium),
    };
    let limitation = match rule.category {
        Category::Sha256 => "El hash identifica esos bytes. Su presencia no demuestra ejecución.",
        Category::JarMetadata | Category::JarContent => {
            "Los campos internos son modificables. Varias señales del mismo JAR comparten origen."
        }
        Category::LogPattern => LOG_LIMITATION,
        Category::Process => {
            "El nombre del proceso es modificable y no identifica su actividad en partida."
        }
        _ => "El nombre o la ruta pueden coincidir con un artefacto ajeno o antiguo.",
    };
    Evidence {
        rule_id: rule.id.clone(),
        family: rule.family.clone(),
        category: rule.category,
        pattern_type: rule.pattern_type,
        confidence,
        source_url: rule.source_url.clone(),
        description: rule.description.clone(),
        criterion: match rule.pattern_type {
            PatternType::Exact => format!("Exacto: {}", rule.pattern),
            PatternType::Regex => format!("Regex: {}", rule.pattern),
            PatternType::Word => format!("Palabra: {}", rule.pattern),
        },
        sha256: (rule.category == Category::Sha256).then(|| observed.clone()),
        observed,
        line,
        log_time,
        status: match rule.category {
            Category::LogPattern => EvidenceStatus::Historical,
            Category::Process => EvidenceStatus::VisibleProcess,
            _ if rule.locations == [Location::Prefetch] => EvidenceStatus::Historical,
            _ => EvidenceStatus::Disk,
        },
        instance_pid: None,
        jar_field: rule.jar_field,
        jar_entry: None,
        archive_member: None,
        limitation,
        module: None,
    }
}
