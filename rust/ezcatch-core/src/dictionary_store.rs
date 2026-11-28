use crate::bounded_read;
use crate::dictionary::{Category, Coverage, Dictionary, MAX_DICTIONARY, PatternType};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
#[derive(Clone, Serialize)]
pub struct DictionaryStatus {
    pub active: Option<DictionaryInfo>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Default, Serialize)]
pub struct RuleCounts {
    pub exact: usize,
    pub regex: usize,
    pub word: usize,
    pub sha256: usize,
}

#[derive(Clone, Serialize)]
pub struct DictionaryInfo {
    pub version: String,
    pub published_at: DateTime<Utc>,
    pub age_days: i64,
    pub rules: usize,
    pub rule_counts: RuleCounts,
    pub module_rules: usize,
    pub module_index_micros: u64,
    pub origin: &'static str,
    pub source: String,
    pub coverage: Vec<Coverage>,
}

pub struct Selection {
    pub dictionary: Dictionary,
    pub info: DictionaryInfo,
}

impl Selection {
    fn new(dictionary: Dictionary, origin: &'static str, source: String) -> Self {
        let mut rule_counts = RuleCounts::default();
        for compiled in &dictionary.rules {
            let rule = &compiled.rule;
            match (rule.category, rule.pattern_type) {
                (Category::Sha256, _) => rule_counts.sha256 += 1,
                (_, PatternType::Exact) => rule_counts.exact += 1,
                (_, PatternType::Regex) => rule_counts.regex += 1,
                (_, PatternType::Word) => rule_counts.word += 1,
            }
        }
        let info = DictionaryInfo {
            version: dictionary.version.to_string(),
            published_at: dictionary.published_at,
            age_days: Utc::now()
                .signed_duration_since(dictionary.published_at)
                .num_days()
                .max(0),
            rules: dictionary.rules.len(),
            rule_counts,
            module_rules: dictionary.modules.len(),
            module_index_micros: dictionary.modules.index_micros,
            origin,
            source,
            coverage: dictionary.coverage.clone(),
        };
        Self { dictionary, info }
    }
}

pub struct Store {
    portable: PathBuf,
    persistent: PathBuf,
}

impl Store {
    pub fn new(portable: PathBuf, persistent: PathBuf) -> Self {
        Self {
            portable,
            persistent,
        }
    }

    fn local(
        &self,
        path: &Path,
        origin: &'static str,
        warnings: &mut Vec<String>,
    ) -> Option<Selection> {
        match self.read_local(path) {
            Ok(Some(dictionary)) => Some(Selection::new(
                dictionary,
                origin,
                path.display().to_string(),
            )),
            Ok(None) => None,
            Err(error) => {
                warnings.push(format!("{origin}: {error:#}"));
                None
            }
        }
    }

    fn read_local(&self, path: &Path) -> Result<Option<Dictionary>> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let dictionary = Dictionary::parse(&bounded_read(file, MAX_DICTIONARY)?)?;
        dictionary.usable()?;
        Ok(Some(dictionary))
    }

    pub fn status(&self) -> (DictionaryStatus, Option<Selection>) {
        let mut warnings = Vec::new();
        let selection = self
            .local(
                &self.persistent.join("dictionary.json"),
                "importado",
                &mut warnings,
            )
            .or_else(|| {
                self.local(
                    &self.portable.join("dictionary.json"),
                    "portátil",
                    &mut warnings,
                )
            });
        (
            DictionaryStatus {
                active: selection.as_ref().map(|selection| selection.info.clone()),
                warnings,
            },
            selection,
        )
    }

    pub fn import(&self, path: &Path) -> Result<()> {
        let bytes = bounded_read(File::open(path)?, MAX_DICTIONARY)?;
        Dictionary::parse(&bytes)?.usable()?;
        let _guard = self.lock()?;
        atomic_write(&self.persistent.join("dictionary.json"), &bytes)
    }

    pub fn clear_import(&self) -> Result<()> {
        let _guard = self.lock()?;
        match fs::remove_file(self.persistent.join("dictionary.json")) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    fn lock(&self) -> Result<File> {
        fs::create_dir_all(&self.persistent)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.persistent.join("dictionary.lock"))?;
        lock.lock()?;
        Ok(lock)
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}

#[cfg(test)]
#[path = "dictionary_store_tests.rs"]
mod tests;
