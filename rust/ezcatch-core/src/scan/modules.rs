use super::{Evidence, EvidenceStatus, Item, ScanState, content, paths};
use crate::dictionary::{Category, Confidence, JarField, ModuleIndex, PatternType};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const MAX_MODULES_PER_ARTIFACT: usize = 64;
pub(super) const MAX_CONFIG: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleEvidenceKind {
    Configuration,
    Resource,
    Metadata,
    Package,
    Mixin,
    Entrypoint,
    ArchiveClass,
    RuntimeClass,
    JcmdClass,
}

impl ModuleEvidenceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Configuration => "Referencia en configuración",
            Self::Resource => "Referencia en recurso",
            Self::Metadata => "Referencia en metadatos",
            Self::Package => "Paquete Java",
            Self::Mixin => "Descriptor de mixin",
            Self::Entrypoint => "Descriptor de entrypoint",
            Self::ArchiveClass => "Clase en el JAR",
            Self::RuntimeClass => "Evento de carga JVM",
            Self::JcmdClass => "Clase observada mediante jcmd",
        }
    }
}

#[derive(Serialize)]
pub struct ModuleEvidence {
    pub name: String,
    pub categories: Vec<String>,
    pub source_urls: Vec<String>,
    pub kind: ModuleEvidenceKind,
    pub anchored: bool,
    pub structural_modules: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_jar: Option<String>,
}

#[derive(Default, Serialize)]
pub struct ModuleStats {
    pub archives: usize,
    pub archive_micros: u64,
    pub classes: usize,
    pub runtime_classes: usize,
    pub config_files: usize,
    pub reported: usize,
}

impl ModuleStats {
    pub(super) fn merge(&mut self, other: Self) {
        self.archives += other.archives;
        self.archive_micros += other.archive_micros;
        self.classes += other.classes;
        self.runtime_classes += other.runtime_classes;
        self.config_files += other.config_files;
        self.reported += other.reported;
    }
}

struct Observation {
    original: String,
    entry: Option<String>,
    kind: ModuleEvidenceKind,
    anchored: bool,
}

#[derive(Default)]
pub(super) struct Observations {
    entries: BTreeMap<usize, Observation>,
}

impl Observations {
    pub(super) fn class(&mut self, index: &ModuleIndex, class: &str, entry: &str) {
        index.class_matches(class, |id, anchored, direct| {
            let kind = if direct {
                ModuleEvidenceKind::ArchiveClass
            } else {
                ModuleEvidenceKind::Package
            };
            self.add(id, class, Some(entry), kind, anchored);
        });
    }

    fn add(
        &mut self,
        id: usize,
        original: &str,
        entry: Option<&str>,
        kind: ModuleEvidenceKind,
        anchored: bool,
    ) {
        if self
            .entries
            .get(&id)
            .is_some_and(|prior| (prior.kind, prior.anchored) >= (kind, anchored))
        {
            return;
        }
        if !self.entries.contains_key(&id) && self.entries.len() >= MAX_MODULES_PER_ARTIFACT {
            return;
        }
        self.entries.insert(
            id,
            Observation {
                original: original.to_owned(),
                entry: entry.map(str::to_owned),
                kind,
                anchored,
            },
        );
    }

    pub(super) fn resource(&mut self, index: &ModuleIndex, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path);
        if let Some((stem, ext)) = name.rsplit_once('.')
            && matches!(ext, "json" | "toml" | "cfg" | "properties" | "yml" | "yaml")
            && let Some(id) = index.label_match(stem)
        {
            self.add(id, path, Some(path), ModuleEvidenceKind::Resource, false);
        }
    }

    pub(super) fn signal(&mut self, index: &ModuleIndex, signal: &content::Signal) {
        let kind = match signal.field {
            Some(JarField::Entrypoint) => ModuleEvidenceKind::Entrypoint,
            Some(
                JarField::MixinPlugin
                | JarField::MixinPackage
                | JarField::MixinConfig
                | JarField::MixinClass,
            ) => ModuleEvidenceKind::Mixin,
            Some(JarField::Manifest | JarField::Name) => ModuleEvidenceKind::Metadata,
            _ => return,
        };
        let value = signal
            .value
            .split_once('=')
            .map_or(signal.value.as_str(), |(_, value)| value);
        if let Some(id) = index.label_match(value) {
            self.add(id, &signal.value, Some(&signal.entry), kind, false);
        }
        if matches!(
            kind,
            ModuleEvidenceKind::Entrypoint | ModuleEvidenceKind::Mixin
        ) || signal.field == Some(JarField::Manifest)
        {
            index.class_matches(value, |id, anchored, direct| {
                if direct {
                    self.add(id, &signal.value, Some(&signal.entry), kind, anchored);
                }
            });
        }
    }

    pub(super) fn configuration(
        &mut self,
        index: &ModuleIndex,
        bytes: &[u8],
        is_toml: bool,
        entry: Option<&str>,
    ) {
        let doc: Option<Value> = if is_toml {
            std::str::from_utf8(bytes)
                .ok()
                .and_then(|text| text.parse::<toml::Value>().ok())
                .and_then(|parsed| serde_json::to_value(parsed).ok())
        } else {
            serde_json::from_slice(bytes).ok()
        };
        let Some(doc) = doc else {
            return;
        };
        let mut budget = 1024;
        for (key, group) in doc.as_object().into_iter().flatten() {
            if index.config_key(key) {
                self.configuration_group(index, group, entry, 1, &mut budget);
            }
        }
    }

    fn configuration_group(
        &mut self,
        index: &ModuleIndex,
        group: &Value,
        entry: Option<&str>,
        nested: usize,
        budget: &mut usize,
    ) {
        for (label, child) in group.as_object().into_iter().flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            if let Some(id) = index.label_match(label) {
                self.add(id, label, entry, ModuleEvidenceKind::Configuration, false);
            } else if nested > 0 {
                self.configuration_group(index, child, entry, nested - 1, budget);
            }
        }
        for item in group.as_array().into_iter().flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            if let Some(label) = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
                && let Some(id) = index.label_match(label)
            {
                self.add(id, label, entry, ModuleEvidenceKind::Configuration, false);
            }
        }
    }

    pub(super) fn report(
        self,
        item: &Item<'_>,
        member: Option<&str>,
        index: &ModuleIndex,
        state: &mut ScanState<'_>,
    ) {
        let structural = self
            .entries
            .iter()
            .filter(|(id, observation)| {
                observation.kind == ModuleEvidenceKind::ArchiveClass && index.rule(**id).distinctive
            })
            .map(|(_, observation)| observation.original.split('$').next().unwrap_or_default())
            .collect::<HashSet<_>>()
            .len();
        let anchored = self.entries.iter().any(|(id, observation)| {
            observation.kind == ModuleEvidenceKind::ArchiveClass
                && observation.anchored
                && index.rule(*id).distinctive
        });
        let references = self
            .entries
            .iter()
            .filter(|(id, observation)| {
                index.rule(**id).distinctive
                    && observation.kind == ModuleEvidenceKind::Configuration
            })
            .count();
        let structurally_related = anchored && structural >= index.minimum_classes;
        if !structurally_related && references < index.minimum_references {
            return;
        }
        for (id, observation) in self.entries {
            if !structurally_related && observation.kind != ModuleEvidenceKind::Configuration {
                continue;
            }
            let mut record = module_evidence(
                index,
                id,
                observation.kind,
                observation.original,
                observation.anchored,
            );
            record.jar_entry = observation.entry;
            record.archive_member = member.map(str::to_owned);
            if let Some(info) = &mut record.module {
                info.structural_modules = structural;
            }
            if structurally_related
                && structural >= index.medium_classes
                && observation.kind == ModuleEvidenceKind::ArchiveClass
                && index.rule(id).distinctive
            {
                record.confidence = Confidence::Medium;
            }
            state.module_stats.reported += 1;
            state.record(item, record);
        }
    }
}

pub(super) fn runtime_match(index: &ModuleIndex, class: &str) -> Option<(usize, bool)> {
    let mut matched = None;
    index.class_matches(class, |id, anchored, direct| {
        if direct && anchored && index.rule(id).distinctive {
            matched.get_or_insert((id, anchored));
        }
    });
    matched
}

pub(super) fn external_config(
    path: &Path,
    ext: &str,
    item: &Item<'_>,
    index: &ModuleIndex,
    state: &mut ScanState<'_>,
) {
    let Ok(file) = paths::open_regular(path) else {
        return;
    };
    if file
        .metadata()
        .is_ok_and(|meta| meta.len() <= MAX_CONFIG as u64)
        && let Ok(bytes) = crate::bounded_read(file, MAX_CONFIG)
    {
        state.module_stats.config_files += 1;
        let mut observations = Observations::default();
        observations.configuration(index, &bytes, ext == "toml", None);
        observations.report(item, None, index, state);
    }
}

pub(super) fn module_evidence(
    index: &ModuleIndex,
    id: usize,
    kind: ModuleEvidenceKind,
    value: String,
    anchored: bool,
) -> Evidence {
    let rule = index.rule(id);
    let (status, limitation) = match kind {
        ModuleEvidenceKind::ArchiveClass => (
            EvidenceStatus::Disk,
            "Nombre de entrada de clase en el JAR. La coincidencia no identifica una familia ni acredita carga o uso.",
        ),
        ModuleEvidenceKind::JcmdClass => (
            EvidenceStatus::JvmSnapshot,
            "Clase presente cuando la JVM respondió a jcmd. Su nombre es un indicio de módulo genérico. No demuestra activación ni uso.",
        ),
        ModuleEvidenceKind::RuntimeClass => (
            EvidenceStatus::VerifiedLoaded,
            "El registro de la JVM documenta un evento de carga en esa sesión. La clase puede haberse descargado. No demuestra activación ni uso.",
        ),
        _ => (
            EvidenceStatus::Disk,
            "Referencia de nombre. No acredita por sí sola la identidad, la carga ni el uso de un módulo.",
        ),
    };
    Evidence {
        rule_id: rule.id.clone(),
        family: String::new(),
        category: Category::Module,
        pattern_type: PatternType::Exact,
        confidence: Confidence::Low,
        source_url: rule.sources[0].clone(),
        description: kind.label().to_owned(),
        criterion: format!("Nombre o alias normalizado de {}", rule.name),
        observed: value,
        line: None,
        log_time: None,
        sha256: None,
        status,
        instance_pid: None,
        jar_field: None,
        jar_entry: None,
        archive_member: None,
        limitation,
        module: Some(ModuleEvidence {
            name: rule.name.clone(),
            categories: rule.categories.clone(),
            source_urls: rule.sources.clone(),
            kind,
            anchored,
            structural_modules: 0,
            origin_jar: None,
        }),
    }
}
