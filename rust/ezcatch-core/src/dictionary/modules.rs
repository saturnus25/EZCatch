use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModuleRule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub categories: Vec<String>,
    pub sources: Vec<String>,
    pub distinctive: bool,
    pub enabled: bool,
}

#[derive(Deserialize)]
pub(super) struct ModuleDocument {
    pub prefixes: Vec<String>,
    pub suffixes: Vec<String>,
    pub context_segments: Vec<String>,
    pub exclude_segments: Vec<String>,
    pub config_keys: Vec<String>,
    pub minimum_classes: usize,
    pub medium_classes: usize,
    pub minimum_references: usize,
    pub entries: Vec<ModuleRule>,
}

#[derive(Default)]
pub struct ModuleIndex {
    rules: Vec<ModuleRule>,
    aliases: HashMap<String, usize>,
    prefixes: Vec<String>,
    suffixes: Vec<String>,
    context: HashSet<String>,
    exclude: HashSet<String>,
    config_keys: HashSet<String>,
    pub minimum_classes: usize,
    pub medium_classes: usize,
    pub minimum_references: usize,
    pub index_micros: u64,
}

impl ModuleIndex {
    pub(super) fn build(
        document: Option<ModuleDocument>,
        ids: &mut HashSet<String>,
    ) -> Result<Self> {
        let Some(doc) = document else {
            return Ok(Self::default());
        };
        let start = Instant::now();
        ensure!(
            doc.medium_classes >= doc.minimum_classes,
            "umbrales de módulos incoherentes"
        );
        let tokens = |values: Vec<String>| -> Result<Vec<String>> {
            values
                .iter()
                .map(|value| {
                    let mut buffer = [0; 96];
                    let token = normalize(value, &mut buffer).ok_or_else(|| {
                        anyhow::anyhow!("nombre normalizado inválido para módulos")
                    })?;
                    Ok(token.to_owned())
                })
                .collect()
        };
        let mut index = Self {
            prefixes: tokens(doc.prefixes)?,
            suffixes: tokens(doc.suffixes)?,
            context: tokens(doc.context_segments)?.into_iter().collect(),
            exclude: tokens(doc.exclude_segments)?.into_iter().collect(),
            config_keys: tokens(doc.config_keys)?.into_iter().collect(),
            minimum_classes: doc.minimum_classes,
            medium_classes: doc.medium_classes,
            minimum_references: doc.minimum_references,
            ..Self::default()
        };
        for rule in doc.entries {
            ensure!(ids.insert(rule.id.clone()), "ID duplicado: {}", rule.id);
            let aliases = tokens(
                std::iter::once(rule.name.clone())
                    .chain(rule.aliases.iter().cloned())
                    .collect(),
            )?;
            ensure!(
                aliases.iter().all(|alias| alias.len() >= 3),
                "nombre de módulo demasiado corto: {}",
                rule.id
            );
            if !rule.enabled {
                continue;
            }
            ensure!(
                !rule.sources.is_empty(),
                "módulo activo sin fuente: {}",
                rule.id
            );
            let target = index.rules.len();
            for token in aliases {
                let prior = index.aliases.insert(token, target);
                ensure!(
                    prior.is_none_or(|prior| prior == target),
                    "alias de módulos ambiguo: {}",
                    rule.id
                );
            }
            index.rules.push(rule);
        }
        index.index_micros = start.elapsed().as_micros().try_into().unwrap_or(u64::MAX);
        Ok(index)
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
    pub fn rule(&self, id: usize) -> &ModuleRule {
        &self.rules[id]
    }

    pub fn label_match(&self, label: &str) -> Option<usize> {
        let mut buffer = [0; 96];
        self.aliases.get(normalize(label, &mut buffer)?).copied()
    }

    pub(crate) fn config_key(&self, key: &str) -> bool {
        let mut buffer = [0; 96];
        normalize(key, &mut buffer).is_some_and(|key| self.config_keys.contains(key))
    }

    pub(crate) fn class_matches(&self, class: &str, mut emit: impl FnMut(usize, bool, bool)) {
        let (package, simple) = class.rsplit_once('.').unwrap_or(("", class));
        let mut anchored = false;
        let mut buffer = [0; 96];
        for segment in package.split('.') {
            if let Some(token) = normalize(segment, &mut buffer) {
                if self.exclude.contains(token) {
                    return;
                }
                anchored |= self.context.contains(token);
            }
        }
        for part in simple.split('$').take(8) {
            let Some(key) = normalize(part, &mut buffer) else {
                continue;
            };
            let found = self
                .aliases
                .get(key)
                .map(|value| (*value, false))
                .or_else(|| {
                    self.prefixes
                        .iter()
                        .filter_map(|prefix| key.strip_prefix(prefix))
                        .find_map(|suffix| {
                            self.aliases.get(suffix).copied().or_else(|| {
                                self.suffixes
                                    .iter()
                                    .filter_map(|end| suffix.strip_suffix(end))
                                    .find_map(|value| self.aliases.get(value).copied())
                            })
                        })
                        .map(|value| (value, true))
                })
                .or_else(|| {
                    self.suffixes
                        .iter()
                        .filter_map(|end| key.strip_suffix(end))
                        .find_map(|value| self.aliases.get(value).map(|id| (*id, true)))
                });
            if let Some((id, wrapper)) = found {
                emit(id, anchored || wrapper, true);
            }
        }
        if anchored {
            for segment in package.split('.').rev().take(8) {
                if let Some(id) = self.label_match(segment) {
                    emit(id, false, false);
                }
            }
        }
    }
}

fn normalize<'a>(value: &str, buffer: &'a mut [u8; 96]) -> Option<&'a str> {
    if value.len() > 160 {
        return None;
    }
    let mut len = 0;
    for b in value.bytes() {
        match b {
            b' ' | b'-' | b'_' | b'\t' => {}
            b if b.is_ascii_alphanumeric() && len < buffer.len() => {
                buffer[len] = b.to_ascii_lowercase();
                len += 1;
            }
            _ => return None,
        }
    }
    if len < 2 {
        return None;
    }
    std::str::from_utf8(&buffer[..len]).ok()
}
