use super::classfile;
use super::modules::{MAX_CONFIG, Observations};
use super::paths::open_regular;
use crate::dictionary::{JarField, ModuleIndex};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, Instant};
use zip::ZipArchive;

pub(super) const MAX_ARCHIVE: u64 = 64 * 1024 * 1024;
pub(super) const MAX_HASH: u64 = 64 * 1024 * 1024;
const MAX_RECORD: usize = 64 * 1024;
const MAX_DIRECTORY: u32 = 4 * 1024 * 1024;
const MAX_ENTRIES: u16 = 40_000;

pub(super) fn sha256(path: &Path, should_stop: impl Fn() -> bool) -> io::Result<Option<String>> {
    let mut file = open_regular(path)?;
    if file.metadata()?.len() > MAX_HASH {
        return Ok(None);
    }
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut total = 0;
    loop {
        if should_stop() {
            return Ok(None);
        }
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(Some(format!("{:x}", hash.finalize())));
        }
        total += count as u64;
        if total > MAX_HASH {
            return Ok(None);
        }
        hash.update(&buffer[..count]);
    }
}

pub(super) fn has_zip_header(path: &Path) -> io::Result<bool> {
    let mut header = [0; 4];
    match open_regular(path)?.read_exact(&mut header) {
        Ok(()) => Ok(header == [b'P', b'K', 3, 4]),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) struct Signal {
    pub field: Option<JarField>,
    pub value: String,
    pub entry: String,
}

#[derive(Default)]
pub(super) struct ArchiveMember {
    pub path: Option<String>,
    pub signals: Vec<Signal>,
    pub modules: Observations,
    pub classes: usize,
}

#[derive(Default)]
pub(super) struct ArchiveMetadata {
    pub members: Vec<ArchiveMember>,
    pub warnings: Vec<String>,
}

const MAX_NESTING: usize = 2;
const MAX_NESTED: usize = 12;
const MAX_NESTED_SIZE: usize = 4 * 1024 * 1024;
const MAX_EXPANDED: usize = 16 * 1024 * 1024;
const MAX_ALL_ENTRIES: usize = 48_000;
const MAX_DESCRIPTORS: usize = 32;
const MAX_CLASS_FILES: usize = 32;
const MAX_CLASS_SIZE: usize = 256 * 1024;
const MAX_SIGNALS: usize = 24_576;
const MAX_ENTRY_PATH: usize = 300;

struct Budget<'a> {
    stop: &'a dyn Fn() -> bool,
    entrypoint_candidate: &'a dyn Fn(&str) -> bool,
    record_candidate: &'a dyn Fn(JarField, &str) -> bool,
    modules: &'a ModuleIndex,
    deadline: Instant,
    expanded: usize,
    nested: usize,
    entries: usize,
    descriptors: usize,
    class_files: usize,
    signals: usize,
}

impl Budget<'_> {
    fn check(&self) -> Result<()> {
        ensure!(
            !(self.stop)() && Instant::now() < self.deadline,
            "se alcanzó el límite de tiempo del JAR o se canceló el análisis"
        );
        Ok(())
    }
}

pub(super) fn inspect(
    path: &Path,
    should_stop: impl Fn() -> bool,
    entrypoint_candidate: impl Fn(&str) -> bool,
    record_candidate: impl Fn(JarField, &str) -> bool,
    modules: &ModuleIndex,
) -> Result<ArchiveMetadata> {
    let file = open_regular(path)?;
    let size = file.metadata()?.len();
    let mut result = ArchiveMetadata::default();
    let mut budget = Budget {
        stop: &should_stop,
        entrypoint_candidate: &entrypoint_candidate,
        record_candidate: &record_candidate,
        modules,
        deadline: Instant::now() + Duration::from_millis(750),
        expanded: 0,
        nested: 0,
        entries: 0,
        descriptors: 0,
        class_files: 0,
        signals: 0,
    };
    inspect_member(file, size, None, 0, &mut result, &mut budget)?;
    Ok(result)
}

fn inspect_member<R: Read + Seek>(
    mut reader: R,
    size: u64,
    path: Option<String>,
    depth: usize,
    result: &mut ArchiveMetadata,
    budget: &mut Budget<'_>,
) -> Result<()> {
    budget.check()?;
    let regular_entries = check_directory(&mut reader, size)?;
    let mut archive = ZipArchive::new(reader)?;
    budget.entries += archive.len();
    ensure!(
        budget.entries <= MAX_ALL_ENTRIES,
        "demasiadas entradas ZIP acumuladas"
    );
    let mut member = ArchiveMember {
        path,
        ..Default::default()
    };
    let mut declared = Declarations::default();
    for entry in [
        "fabric.mod.json",
        "quilt.mod.json",
        "META-INF/mods.toml",
        "META-INF/neoforge.mods.toml",
        "mcmod.info",
        "META-INF/MANIFEST.MF",
        "META-INF/jarjar/metadata.json",
    ] {
        budget.check()?;
        if !regular_entries.contains(entry) {
            continue;
        }
        let parsed = read_entry(&mut archive, entry, MAX_RECORD, budget).and_then(|bytes| {
            if let Some(bytes) = bytes {
                parse_descriptor(entry, &bytes, &mut member.signals, &mut declared)?;
            }
            Ok(())
        });
        if let Err(error) = parsed {
            warn(result, member.path.as_deref(), entry, &error);
        }
    }
    let mut packages = HashSet::new();
    let mut annotated_candidates = Vec::new();
    let mut local_classes = HashSet::new();
    let declared_classes: HashSet<_> = member
        .signals
        .iter()
        .filter(|signal| signal.field == Some(JarField::Entrypoint))
        .map(|signal| signal.value.clone())
        .collect();
    let mut configurations = BTreeSet::new();
    let check_annotations = member.signals.iter().any(|signal| {
        signal.field.is_none()
            && (signal.value.starts_with("forge:") || signal.value.starts_with("neoforge:"))
    });
    let mut mixins = declared.mixins;
    let mut nested = BTreeSet::new();
    for (index, name) in archive.file_names().enumerate() {
        if index % 64 == 0 {
            budget.check()?;
        }
        if !regular_entries.contains(name) {
            continue;
        }
        if let Some(class) = class_name(name) {
            if check_annotations
                && (budget.entrypoint_candidate)(&class)
                && annotated_candidates.len() <= MAX_CLASS_FILES
            {
                annotated_candidates.push((class.clone(), name.to_owned()));
            }
            member.classes += 1;
            if !budget.modules.is_empty() {
                member.modules.class(budget.modules, &class, name);
            }
            if declared_classes.contains(&class) {
                local_classes.insert(class.clone());
            }
            if let Some((package, _)) = class.rsplit_once('.')
                && (budget.record_candidate)(JarField::Package, package)
                && packages.insert(package.to_owned())
            {
                signal(&mut member.signals, JarField::Package, package, name);
            }
            if (budget.record_candidate)(JarField::Class, &class) {
                signal(&mut member.signals, JarField::Class, &class, name);
            }
        } else if name.rsplit('/').next().is_some_and(|base| {
            base.ends_with(".mixins.json") || base.starts_with("mixins.") && base.ends_with(".json")
        }) {
            mixins.insert(name.to_owned());
        } else if name.to_ascii_lowercase().ends_with(".jar") {
            nested.insert(name.to_owned());
        } else {
            if (budget.record_candidate)(JarField::Resource, name) {
                signal(&mut member.signals, JarField::Resource, name, name);
            }
            if !budget.modules.is_empty() {
                member.modules.resource(budget.modules, name);
                if let Some((stem, ext)) = name
                    .rsplit('/')
                    .next()
                    .and_then(|base| base.rsplit_once('.'))
                    && matches!(ext, "json" | "toml")
                    && budget.modules.config_key(stem)
                    && configurations.len() < 4
                {
                    configurations.insert(name.to_owned());
                }
            }
        }
        if member.signals.len() + budget.signals >= MAX_SIGNALS {
            bail_signals(result, member.path.as_deref());
            break;
        }
    }
    // An entrypoint declaration may reference a class from a dependency.
    member.signals.retain(|signal| {
        signal.field != Some(JarField::Entrypoint) || local_classes.contains(&signal.value)
    });
    let forge_ids: Vec<_> = member
        .signals
        .iter()
        .filter(|signal| signal.field.is_none())
        .filter_map(|signal| {
            signal
                .value
                .strip_prefix("forge:")
                .or_else(|| signal.value.strip_prefix("neoforge:"))
        })
        .map(str::to_owned)
        .collect();
    let forge_ids: Vec<_> = forge_ids.iter().map(String::as_str).collect();
    for (class, entry) in annotated_candidates {
        if budget.class_files >= MAX_CLASS_FILES {
            warn(
                result,
                member.path.as_deref(),
                &entry,
                &anyhow::anyhow!("límite de clases para comprobar @Mod"),
            );
            break;
        }
        budget.class_files += 1;
        let parsed = read_entry(&mut archive, &entry, MAX_CLASS_SIZE, budget).and_then(|bytes| {
            if let Some(bytes) = bytes
                && classfile::mod_entrypoint(&bytes, &class, &forge_ids)
                    .context("estructura de clase Java inválida")?
            {
                signal(&mut member.signals, JarField::Entrypoint, &class, &entry);
            }
            Ok(())
        });
        if let Err(error) = parsed {
            warn(result, member.path.as_deref(), &entry, &error);
        }
    }
    for entry in mixins {
        budget.check()?;
        if !regular_entries.contains(entry.as_str()) {
            continue;
        }
        let parsed = read_entry(&mut archive, &entry, MAX_RECORD, budget).and_then(|bytes| {
            if let Some(bytes) = bytes {
                parse_mixin(&entry, &bytes, &mut member.signals)?;
            }
            Ok(())
        });
        if let Err(error) = parsed {
            warn(result, member.path.as_deref(), &entry, &error);
        }
    }
    for name in configurations {
        budget.check()?;
        if let Ok(Some(bytes)) = read_entry(&mut archive, &name, MAX_CONFIG, budget) {
            member.modules.configuration(
                budget.modules,
                &bytes,
                name.ends_with(".toml"),
                Some(&name),
            );
        }
    }
    if !budget.modules.is_empty() {
        for signal in &member.signals {
            member.modules.signal(budget.modules, signal);
        }
    }
    if budget.signals + member.signals.len() > MAX_SIGNALS {
        member
            .signals
            .truncate(MAX_SIGNALS.saturating_sub(budget.signals));
        bail_signals(result, member.path.as_deref());
    }
    budget.signals += member.signals.len();
    let parent = member.path.clone();
    result.members.push(member);
    // Inspect declared members first. Their content belongs to each nested JAR.
    for entry in declared
        .nested
        .iter()
        .chain(nested.iter().filter(|p| !declared.nested.contains(*p)))
    {
        budget.check()?;
        if !regular_entries.contains(entry.as_str()) {
            continue;
        }
        if depth >= MAX_NESTING || budget.nested >= MAX_NESTED {
            warn(
                result,
                parent.as_deref(),
                entry,
                &anyhow::anyhow!("límite de JAR anidados"),
            );
            break;
        }
        budget.nested += 1;
        let path = parent
            .as_ref()
            .map_or_else(|| entry.clone(), |p| format!("{p}!/{entry}"));
        let inspected =
            read_entry(&mut archive, entry, MAX_NESTED_SIZE, budget).and_then(|bytes| {
                if let Some(bytes) = bytes {
                    let size = bytes.len() as u64;
                    inspect_member(
                        Cursor::new(bytes),
                        size,
                        Some(path),
                        depth + 1,
                        result,
                        budget,
                    )?;
                }
                Ok(())
            });
        if let Err(error) = inspected {
            warn(result, parent.as_deref(), entry, &error);
        }
    }
    Ok(())
}

fn bail_signals(result: &mut ArchiveMetadata, member: Option<&str>) {
    warn(
        result,
        member,
        "JAR",
        &anyhow::anyhow!("límite de señales internas"),
    );
}

fn warn(result: &mut ArchiveMetadata, member: Option<&str>, entry: &str, error: &anyhow::Error) {
    if result.warnings.len() < 32 {
        let prefix = member.map_or_else(String::new, |name| format!("{name}!/"));
        result.warnings.push(format!("{prefix}{entry}: {error}"));
    }
}

fn read_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    limit: usize,
    budget: &mut Budget<'_>,
) -> Result<Option<Vec<u8>>> {
    let mut entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if limit == MAX_RECORD {
        budget.descriptors += 1;
        ensure!(
            budget.descriptors <= MAX_DESCRIPTORS,
            "límite de descriptores JAR"
        );
    }
    ensure!(
        entry.is_file()
            && !entry.is_symlink()
            && entry.size() <= limit as u64
            && entry.compressed_size() <= limit as u64 + 64 * 1024
            && entry.size() <= entry.compressed_size().saturating_mul(128),
        "entrada JAR fuera de los límites de tamaño o compresión"
    );
    let expected = entry.size() as usize;
    ensure!(
        budget.expanded + expected <= MAX_EXPANDED,
        "límite de descompresión por JAR"
    );
    let mut bytes = Vec::with_capacity(expected);
    let mut buffer = [0; 8192];
    loop {
        budget.check()?;
        let max = buffer.len().min(expected.saturating_sub(bytes.len()) + 1);
        let count = entry.read(&mut buffer[..max])?;
        if count == 0 {
            break;
        }
        budget.expanded += count;
        ensure!(
            budget.expanded <= MAX_EXPANDED && bytes.len() + count <= expected,
            "entrada ZIP más larga de lo declarado"
        );
        bytes.extend_from_slice(&buffer[..count]);
    }
    ensure!(
        bytes.len() == expected,
        "longitud de entrada ZIP incoherente"
    );
    Ok(Some(bytes))
}

#[derive(Default)]
struct Declarations {
    mixins: BTreeSet<String>,
    nested: BTreeSet<String>,
}

fn parse_descriptor(
    entry: &str,
    bytes: &[u8],
    signals: &mut Vec<Signal>,
    declared: &mut Declarations,
) -> Result<()> {
    match entry {
        "fabric.mod.json" | "quilt.mod.json" => {
            let doc: Value =
                serde_json::from_slice(bytes).context("metadatos JSON del mod inválidos")?;
            let fabric = entry == "fabric.mod.json";
            let (namespace, loader, name) = if fabric {
                ("fabric", &doc, doc.get("name"))
            } else {
                (
                    "quilt",
                    &doc["quilt_loader"],
                    doc.pointer("/quilt_loader/metadata/name"),
                )
            };
            if identity(
                signals,
                entry,
                namespace,
                loader["id"].as_str(),
                name.and_then(Value::as_str),
            ) {
                if let Some(groups) = loader["entrypoints"].as_object() {
                    for group in groups.values() {
                        for item in group
                            .as_array()
                            .into_iter()
                            .flatten()
                            .chain(group.as_str().map(|_| group))
                        {
                            let value = item.as_str().or_else(|| {
                                matches!(item["adapter"].as_str(), None | Some("default"))
                                    .then(|| item["value"].as_str())
                                    .flatten()
                            });
                            if let Some(class) = value.and_then(java_entrypoint) {
                                signal(signals, JarField::Entrypoint, class, entry);
                            }
                        }
                    }
                }
                let mixins = if fabric {
                    &doc["mixins"]
                } else {
                    &doc["mixin"]
                };
                add_paths(&mut declared.mixins, mixins, "config", ".json");
                add_paths(&mut declared.nested, &loader["jars"], "file", ".jar");
            }
        }
        "mcmod.info" => {
            let doc: Value =
                serde_json::from_slice(bytes).context("metadatos Forge clásicos inválidos")?;
            let mods = doc
                .as_array()
                .or_else(|| doc["modList"].as_array())
                .context("lista de mods Forge clásicos ausente")?;
            for record in mods {
                identity(
                    signals,
                    entry,
                    "forge",
                    record["modid"].as_str(),
                    record["name"].as_str(),
                );
            }
        }
        "META-INF/MANIFEST.MF" => manifest(std::str::from_utf8(bytes)?, signals, declared),
        "META-INF/jarjar/metadata.json" => {
            let doc: Value =
                serde_json::from_slice(bytes).context("metadatos Jar-in-Jar inválidos")?;
            add_paths(&mut declared.nested, &doc["jars"], "path", ".jar");
        }
        _ => {
            let doc = std::str::from_utf8(bytes)?
                .parse::<toml::Value>()
                .context("metadatos TOML del mod inválidos")?;
            let namespace = if entry.ends_with("/neoforge.mods.toml") {
                "neoforge"
            } else {
                "forge"
            };
            for record in doc
                .get("mods")
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
            {
                identity(
                    signals,
                    entry,
                    namespace,
                    record.get("modId").and_then(toml::Value::as_str),
                    record.get("displayName").and_then(toml::Value::as_str),
                );
            }
            for config in doc
                .get("mixins")
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(name) = config.get("config").and_then(toml::Value::as_str) {
                    add_path(&mut declared.mixins, name, ".json");
                }
            }
        }
    }
    Ok(())
}

fn identity(
    signals: &mut Vec<Signal>,
    entry: &str,
    namespace: &str,
    id: Option<&str>,
    name: Option<&str>,
) -> bool {
    if let Some(name) = name {
        signal(signals, JarField::Name, name.trim(), entry);
    }
    let Some(id) = id.filter(|id| is_mod_id(id)) else {
        return false;
    };
    signals.push(Signal {
        field: None,
        value: format!("{namespace}:{id}"),
        entry: entry.into(),
    });
    true
}

fn add_paths(paths: &mut BTreeSet<String>, value: &Value, key: &str, extension: &str) {
    for item in value
        .as_array()
        .into_iter()
        .flatten()
        .chain(value.as_str().map(|_| value))
    {
        if let Some(path) = item.as_str().or_else(|| item[key].as_str()) {
            add_path(paths, path, extension);
        }
    }
}

fn add_path(paths: &mut BTreeSet<String>, path: &str, extension: &str) {
    if paths.len() < MAX_ALL_ENTRIES
        && safe_entry(path)
        && path.to_ascii_lowercase().ends_with(extension)
    {
        paths.insert(path.to_owned());
    }
}

fn manifest(text: &str, signals: &mut Vec<Signal>, declared: &mut Declarations) {
    let mut main = Vec::<String>::new();
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        if let Some(continuation) = line.strip_prefix(' ') {
            if let Some(previous) = main.last_mut() {
                previous.push_str(continuation);
            }
        } else {
            main.push(line.to_owned());
        }
    }
    for line in main {
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        if key == "mixinconfigs" {
            for path in value.split(',') {
                add_path(&mut declared.mixins, path.trim(), ".json");
            }
        }
        if matches!(key.as_str(), "main-class" | "fmlcoreplugin" | "tweakclass")
            && let Some(class) = java_entrypoint(value)
        {
            signal(signals, JarField::Entrypoint, class, "META-INF/MANIFEST.MF");
        }
        if matches!(
            key.as_str(),
            "implementation-title"
                | "specification-title"
                | "automatic-module-name"
                | "main-class"
                | "fmlcoreplugin"
                | "tweakclass"
        ) {
            signal(
                signals,
                JarField::Manifest,
                &format!("{key}={value}"),
                "META-INF/MANIFEST.MF",
            );
        }
    }
}

fn parse_mixin(entry: &str, bytes: &[u8], signals: &mut Vec<Signal>) -> Result<()> {
    let doc: Value = serde_json::from_slice(bytes).context("configuración de mixins inválida")?;
    let package = doc["package"]
        .as_str()
        .filter(|value| qualified_name(value));
    let plugin = doc["plugin"].as_str().filter(|value| qualified_name(value));
    let declares_mixins = ["mixins", "client", "server"]
        .iter()
        .any(|key| doc[key].is_array());
    if (package.is_some() && declares_mixins) || plugin.is_some() {
        signal(signals, JarField::MixinConfig, entry, entry);
        if let Some(package) = package {
            signal(signals, JarField::MixinPackage, package, entry);
        }
        if let Some(plugin) = plugin {
            signal(signals, JarField::MixinPlugin, plugin, entry);
        }
        if let Some(package) = package {
            for field in ["mixins", "client", "server"] {
                for class in doc[field]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .take(128)
                {
                    let qualified = format!("{package}.{class}");
                    if qualified_name(&qualified) {
                        signal(signals, JarField::MixinClass, &qualified, entry);
                    }
                }
            }
        }
    }
    Ok(())
}

fn signal(signals: &mut Vec<Signal>, field: JarField, value: &str, entry: &str) {
    if (1..=MAX_ENTRY_PATH).contains(&value.len())
        && !value.chars().any(char::is_control)
        && signals.len() < MAX_SIGNALS
    {
        signals.push(Signal {
            field: Some(field),
            value: value.to_owned(),
            entry: entry.to_owned(),
        });
    }
}

fn safe_entry(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_ENTRY_PATH
        && !name.contains(['\\', ':', '!'])
        && !name.chars().any(char::is_control)
        && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

pub(super) fn qualified_name(name: &str) -> bool {
    name.split('.').all(|part| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '$'))
            && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
    })
}

fn java_entrypoint(value: &str) -> Option<&str> {
    let class = value.split_once("::").map_or(value, |(class, _)| class);
    qualified_name(class).then_some(class)
}

fn class_name(entry: &str) -> Option<String> {
    let path = match entry.strip_prefix("META-INF/versions/") {
        Some(versioned) => {
            let (version, class) = versioned.split_once('/')?;
            version
                .parse::<u16>()
                .ok()
                .filter(|version| *version >= 9)?;
            class
        }
        None => entry,
    };
    let name = path.strip_suffix(".class")?.replace('/', ".");
    qualified_name(&name).then_some(name)
}

fn is_mod_id(id: &str) -> bool {
    (2..=128).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

fn check_directory(file: &mut (impl Read + Seek), size: u64) -> Result<HashSet<String>> {
    ensure!(
        (22..=MAX_ARCHIVE).contains(&size),
        "tamaño de ZIP no admitido"
    );
    let tail = size.min(65_557);
    file.seek(SeekFrom::Start(size - tail))?;
    let mut bytes = vec![0; tail as usize];
    file.read_exact(&mut bytes)?;
    let index = (0..=bytes.len() - 22)
        .rev()
        .find(|&index| {
            bytes[index..].starts_with(b"PK\x05\x06")
                && usize::from(le16(&bytes[index + 20..])) == bytes.len() - index - 22
        })
        .context("fin del directorio ZIP ausente")?;
    let record = &bytes[index..];
    let entries = le16(&record[10..]);
    let directory_size = le32(&record[12..]);
    let offset = le32(&record[16..]);
    ensure!(
        le16(&record[4..]) == 0
            && le16(&record[6..]) == 0
            && le16(&record[8..]) == entries
            && entries <= MAX_ENTRIES
            && directory_size <= MAX_DIRECTORY
            && u64::from(offset) + u64::from(directory_size) == size - tail + index as u64,
        "directorio ZIP dividido, ZIP64 o fuera de límites"
    );
    if directory_size == 0 {
        ensure!(entries == 0, "directorio ZIP incoherente");
        return Ok(HashSet::new());
    }
    file.seek(SeekFrom::Start(u64::from(offset)))?;
    let mut directory = vec![0; directory_size as usize];
    file.read_exact(&mut directory)?;
    let mut cursor = 0;
    let mut names = HashSet::new();
    let mut regular_entries = HashSet::new();
    for _ in 0..entries {
        let entry = &directory[cursor..];
        ensure!(
            entry.len() >= 46 && entry.starts_with(b"PK\x01\x02"),
            "entrada ZIP inválida"
        );
        let local_offset = le32(&entry[42..]);
        ensure!(
            le16(&entry[34..]) == 0
                && le32(&entry[20..]) != u32::MAX
                && le32(&entry[24..]) != u32::MAX
                && local_offset
                    .checked_add(30)
                    .is_some_and(|end| end <= offset),
            "entrada ZIP dividida, ZIP64 o desplazamiento fuera del archivo"
        );
        let name_length = usize::from(le16(&entry[28..]));
        let length =
            46 + name_length + usize::from(le16(&entry[30..])) + usize::from(le16(&entry[32..]));
        ensure!(length <= entry.len(), "entrada ZIP incompleta");
        let name = &entry[46..46 + name_length];
        ensure!(names.insert(name), "el ZIP contiene entradas duplicadas");
        let unix = entry[5] == 3;
        let permissions = le32(&entry[38..]) >> 16;
        let file_type = permissions & 0o170000;
        let flags = le16(&entry[8..]);
        let regular = (!unix || file_type == 0 || file_type == 0o100000)
            && le32(&entry[38..]) & 0x10 == 0
            && flags & 1 == 0;
        if regular
            && let Ok(name) = std::str::from_utf8(name)
            && safe_entry(name)
        {
            regular_entries.insert(name.to_owned());
        }
        cursor += length;
    }
    ensure!(
        cursor == directory.len(),
        "longitud del directorio ZIP incoherente"
    );
    Ok(regular_entries)
}

fn le16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}
