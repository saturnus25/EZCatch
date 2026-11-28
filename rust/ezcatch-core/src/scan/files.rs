use super::{
    Artifact, EvidenceStatus, Item, Profile, Progress, ScanState, content, logs, model, modules,
    parallel::Workers,
    paths::{Kind, Root, is_link, local_path, open_regular, path_key, safe_directory},
};
use crate::dictionary::{Category, ChildKind, CompiledRule, Dictionary, JarField, Location};
use chrono::DateTime;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

pub(super) struct FileJob {
    path: PathBuf,
    relative: PathBuf,
    location: Location,
    kind: Kind,
    profile: Profile,
    meta: fs::Metadata,
    startup_log_reviewed: bool,
}

pub(super) fn walk(
    root: &Root,
    profile: Profile,
    dictionary: &Dictionary,
    state: &mut ScanState,
    visited: &mut HashSet<String>,
    workers: &mut Workers,
    progress: &mut impl FnMut(Progress),
) {
    let limits = profile.limits();
    let mut pending = vec![(root.path.clone(), 0)];
    while let Some((directory, depth)) = pending.pop() {
        if state.stop() || state.entries >= limits.entries {
            break;
        }
        let entries = match safe_directory(&directory).and_then(|()| fs::read_dir(&directory)) {
            Ok(entries) => entries,
            Err(error) => {
                state.warn(Some(&directory), "acceso_directorio", error.to_string());
                continue;
            }
        };
        for entry in entries {
            if state.stop() || state.entries >= limits.entries {
                break;
            }
            state.entries += 1;
            if state.entries.is_multiple_of(64) {
                progress(state.progress("Revisando archivos y artefactos"));
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    state.warn(Some(&directory), "entrada_omitida", error.to_string());
                    continue;
                }
            };
            let path = entry.path();
            if !local_path(&path) {
                state.warn(
                    Some(&path),
                    "ruta_invalida",
                    "La ruta no cumple el formato local permitido.",
                );
                continue;
            }
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) if !is_link(&meta) => meta,
                Ok(_) => {
                    state.warn(
                        Some(&path),
                        "enlace_omitido",
                        "Se omitió un enlace o punto de reanálisis.",
                    );
                    continue;
                }
                Err(error) => {
                    state.warn(Some(&path), "acceso_entrada", error.to_string());
                    continue;
                }
            };
            let relative = path
                .strip_prefix(&root.path)
                .expect("la entrada pertenece a la raíz");
            let location = classify(root.kind, relative);
            if meta.is_dir() {
                let exact_path = relative.to_string_lossy().replace('\\', "/");
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let item = Item {
                    path: Some(&path),
                    name: &name,
                    kind: Artifact::Directory,
                    modified: meta.modified().ok().map(DateTime::from),
                };
                check_directory(
                    &item,
                    &exact_path,
                    location,
                    root.kind,
                    &dictionary.rules,
                    state,
                );
                if descend(root, relative, location, profile) {
                    if depth < limits.depth {
                        pending.push((path, depth + 1));
                    } else {
                        state.warn_once(
                            Some(&path),
                            "limite_profundidad",
                            "Se alcanzó la profundidad máxima del perfil.",
                        );
                    }
                }
            } else if meta.is_file()
                && visited.insert(path_key_with_root(&path, root.kind, location))
            {
                let job = FileJob {
                    startup_log_reviewed: location == Location::MinecraftLogs
                        && state.reviewed_startup_logs.contains(&path_key(&path)),
                    relative: relative.to_owned(),
                    path,
                    location,
                    kind: root.kind,
                    profile,
                    meta,
                };
                if workers.push(job, dictionary, state) {
                    progress(state.progress("Revisando archivos y artefactos"));
                }
            }
        }
    }
    if state.entries >= limits.entries {
        state.warn_once(
            None,
            "limite_entradas",
            "Se alcanzó el máximo de entradas del perfil.",
        );
    }
}

fn path_key_with_root(path: &Path, root: Kind, location: Location) -> String {
    format!("{root:?}:{location:?}:{}", path_key(path))
}

fn classify(kind: Kind, relative: &Path) -> Location {
    match kind {
        Kind::Launcher => Location::Launcher,
        Kind::Prefetch => Location::Prefetch,
        Kind::UserHome => Location::UserHome,
        Kind::Minecraft | Kind::Selected => {
            let area = relative
                .iter()
                .next()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            match area.as_str() {
                "mods" => Location::MinecraftMods,
                "versions" => Location::MinecraftVersions,
                "config" | "defaultconfigs" => Location::MinecraftConfig,
                ".fabric" => Location::MinecraftCache,
                "logs" | "crash-reports" => Location::MinecraftLogs,
                _ => Location::MinecraftRoot,
            }
        }
    }
}

fn descend(root: &Root, relative: &Path, location: Location, profile: Profile) -> bool {
    if matches!(root.kind, Kind::Launcher | Kind::Prefetch | Kind::UserHome) {
        return false;
    }
    if relative.iter().any(|part| {
        matches!(
            part.to_string_lossy().to_ascii_lowercase().as_str(),
            "assets"
                | "libraries"
                | "saves"
                | "screenshots"
                | "profilekeys"
                | "webcache2"
                | "replay_recordings"
        )
    }) {
        return false;
    }
    match location {
        Location::MinecraftMods | Location::MinecraftVersions | Location::MinecraftConfig => true,
        Location::MinecraftLogs | Location::MinecraftCache => profile != Profile::Basic,
        _ => profile == Profile::Deep,
    }
}

fn eligible(rule: &CompiledRule, location: Location, kind: Kind) -> bool {
    rule.rule.locations.contains(&location)
        || (kind == Kind::Selected && rule.rule.locations.contains(&Location::Selected))
}

fn check_directory(
    item: &Item<'_>,
    relative: &str,
    location: Location,
    kind: Kind,
    rules: &[CompiledRule],
    state: &mut ScanState<'_>,
) {
    for rule in rules.iter().filter(|rule| {
        rule.rule.category == Category::Path
            && !rule.rule.required_children.is_empty()
            && eligible(rule, location, kind)
    }) {
        if !rule.matches(relative) {
            state.matches(rule, relative);
            continue;
        }
        let directory = item.path.expect("un directorio tiene una ruta");
        let children_exist = rule.rule.required_children.iter().all(|name| {
            fs::symlink_metadata(directory.join(&name.name)).is_ok_and(|meta| {
                !is_link(&meta)
                    && match name.kind {
                        ChildKind::File => meta.is_file(),
                        ChildKind::Directory => meta.is_dir(),
                    }
            })
        });
        if children_exist && state.matches(rule, relative) {
            let observed = format!(
                "{relative} · entradas: {}",
                rule.rule
                    .required_children
                    .iter()
                    .map(|child| child.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            state.record(item, model::from_rule(rule, observed, None, None));
        } else if !children_exist {
            state.stats_for(rule).checks += 1;
        }
    }
}

pub(super) fn check_file(job: &FileJob, dictionary: &Dictionary, state: &mut ScanState) {
    let FileJob {
        path,
        relative,
        location,
        kind,
        profile,
        meta,
        startup_log_reviewed,
    } = job;
    let (location, kind, profile) = (*location, *kind, *profile);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let item = Item {
        path: Some(path),
        name: &name,
        kind: Artifact::File,
        modified: meta.modified().ok().map(DateTime::from),
    };
    let scoped: Vec<_> = dictionary
        .rules
        .iter()
        .filter(|rule| eligible(rule, location, kind))
        .collect();
    let relative = relative.to_string_lossy().replace('\\', "/");
    let lower_name = name.to_ascii_lowercase();
    let mut name_signal = false;
    for rule in &scoped {
        let value = match rule.rule.category {
            Category::Filename
                if rule.rule.extensions.is_empty()
                    || rule.rule.extensions.iter().any(|extension| {
                        lower_name
                            .strip_suffix(extension)
                            .is_some_and(|stem| stem.ends_with('.'))
                    }) =>
            {
                &*name
            }
            Category::Path if rule.rule.required_children.is_empty() => &relative,
            _ => continue,
        };
        if location == Location::MinecraftLogs && profile == Profile::Basic {
            continue;
        }
        if state.matches(rule, value) {
            name_signal = true;
            let mut record = model::from_rule(rule, value.to_owned(), None, None);
            if location == Location::Prefetch {
                record.status = EvidenceStatus::Historical;
            }
            state.record(&item, record);
        }
    }

    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut archive = ext == "jar"
        || (profile != Profile::Basic && (ext == "zip" || lower_name.ends_with(".jar.disabled")));
    let mod_location = matches!(
        location,
        Location::MinecraftMods | Location::MinecraftVersions
    );
    let jar_rules: Vec<_> = scoped
        .iter()
        .filter(|rule| {
            matches!(
                rule.rule.category,
                Category::JarMetadata | Category::JarContent
            )
        })
        .copied()
        .collect();
    let module_index = &dictionary.modules;
    let inspect_modules = !module_index.is_empty()
        && (mod_location || kind == Kind::Selected || location == Location::MinecraftCache);
    if !module_index.is_empty()
        && profile != Profile::Basic
        && location == Location::MinecraftConfig
        && matches!(ext.as_str(), "json" | "toml")
        && !state.stop()
    {
        modules::external_config(path, &ext, &item, module_index, state);
    }
    if !archive
        && profile != Profile::Basic
        && (mod_location || location == Location::MinecraftCache)
        && (!jar_rules.is_empty() || inspect_modules)
        && (22..=content::MAX_ARCHIVE).contains(&meta.len())
        && !state.stop()
    {
        match content::has_zip_header(path) {
            Ok(recognized) => archive = recognized,
            Err(error) => state.warn(Some(path), "cabecera_omitida", error.to_string()),
        }
    }
    if archive && (!jar_rules.is_empty() || inspect_modules) && !state.stop() {
        let scan_deadline = state.deadline;
        let cancel = state.cancel;
        let deadline = (Instant::now() + Duration::from_millis(750)).min(scan_deadline);
        let stop = || cancel.load(Ordering::Relaxed) || Instant::now() >= deadline;
        let entrypoint_rules: Vec<_> = jar_rules
            .iter()
            .filter(|rule| rule.rule.jar_field == Some(JarField::Entrypoint))
            .collect();
        let mut by_field = HashMap::<_, Vec<_>>::new();
        for rule in &jar_rules {
            by_field.entry(rule.rule.jar_field).or_default().push(*rule);
        }
        let archive_started = Instant::now();
        let metadata = content::inspect(
            path,
            stop,
            |class| {
                profile == Profile::Deep && entrypoint_rules.iter().any(|rule| rule.matches(class))
            },
            |field, value| {
                by_field
                    .get(&Some(field))
                    .is_some_and(|rules| rules.iter().any(|rule| rule.matches(value)))
            },
            module_index,
        );
        state.module_stats.archive_micros += archive_started
            .elapsed()
            .as_micros()
            .try_into()
            .unwrap_or(u64::MAX);
        match metadata {
            Ok(metadata) => {
                for warning in metadata.warnings {
                    state.warn(Some(path), "metadatos_parciales", warning);
                }
                'members: for member in metadata.members {
                    state.module_stats.archives += 1;
                    state.module_stats.classes += member.classes;
                    member
                        .modules
                        .report(&item, member.path.as_deref(), module_index, state);
                    for rule in &jar_rules {
                        if stop() {
                            state.warn(
                                Some(path),
                                "limite_jar",
                                "Se limitó el análisis interno del JAR.",
                            );
                            break 'members;
                        }
                        let matching = member
                            .signals
                            .iter()
                            .enumerate()
                            .take_while(|(index, _)| *index % 64 != 0 || !stop())
                            .map(|(_, signal)| signal)
                            .find(|signal| {
                                signal.field == rule.rule.jar_field && rule.matches(&signal.value)
                            });
                        if let Some(signal) = matching {
                            state.matches(rule, &signal.value);
                            let mut record =
                                model::from_rule(rule, signal.value.clone(), None, None);
                            record.jar_entry = Some(signal.entry.clone());
                            record.archive_member = member.path.clone();
                            state.record(&item, record);
                        } else {
                            state.stats_for(rule).checks += 1;
                        }
                    }
                }
            }
            Err(error) => state.warn(Some(path), "archivo_comprimido_omitido", error.to_string()),
        }
    }
    let hash_rules: Vec<_> = scoped
        .iter()
        .filter(|rule| rule.rule.category == Category::Sha256)
        .copied()
        .collect();
    if (archive || name_signal || mod_location) && !hash_rules.is_empty() && !state.stop() {
        let cancel = state.cancel;
        let deadline = state.deadline;
        match content::sha256(path, || {
            cancel.load(Ordering::Relaxed) || Instant::now() >= deadline
        }) {
            Ok(Some(hash)) => {
                for rule in hash_rules {
                    if state.matches(rule, &hash) {
                        state.record(&item, model::from_rule(rule, hash.clone(), None, None));
                    }
                }
            }
            Ok(None) if !state.stop() => state.warn(
                Some(path),
                "hash_omitido",
                "El archivo excede el límite de hash.",
            ),
            Ok(None) => {}
            Err(error) => state.warn(Some(path), "hash_omitido", error.to_string()),
        }
    }
    let log_rules: Vec<_> = scoped
        .iter()
        .filter(|rule| {
            rule.rule.category == Category::LogPattern
                && !(*startup_log_reviewed
                    && rule.rule.locations.contains(&Location::MinecraftLogs))
        })
        .copied()
        .collect();
    if location == Location::MinecraftLogs
        && profile != Profile::Basic
        && !log_rules.is_empty()
        && logs::relevant_log(&name, meta)
        && !state.stop()
    {
        match open_regular(path) {
            Ok(file) => logs::read_log(&item, meta.len(), &log_rules, state, file, None),
            Err(error) => state.warn(Some(path), "log_omitido", error.to_string()),
        }
    }
}
