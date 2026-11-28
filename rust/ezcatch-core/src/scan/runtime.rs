use super::paths::{self, Kind, Root, path_key};
use super::{Artifact, EvidenceStatus, Item, ScanState, logs, model};
use crate::dictionary::{Category, CompiledRule, Location};
use chrono::{DateTime, Local, NaiveTime, TimeZone, Utc};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

const MAX_STARTUP_SECONDS: i64 = 300;
#[cfg(windows)]
const MAX_JAVA_PROCESSES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Loader {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    Unknown,
}

impl Loader {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::Unknown => "Cargador no identificado",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Correlation {
    DirectoryUnavailable,
    DirectoryShared,
    StartupUnavailable,
    StartupMatched,
    ProcessEnded,
    ProcessUnconfirmed,
}

impl Correlation {
    pub fn label(self) -> &'static str {
        match self {
            Self::DirectoryUnavailable => "Carpeta no identificada o inaccesible",
            Self::DirectoryShared => "Carpeta compartida entre instancias",
            Self::StartupUnavailable => "Arranque sin correlación verificable",
            Self::StartupMatched => "Registro de arranque correlacionado",
            Self::ProcessEnded => "Instancia cerrada durante el análisis",
            Self::ProcessUnconfirmed => "Instancia sin confirmar al finalizar",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Instance {
    pub pid: u32,
    pub started_at: DateTime<Utc>,
    pub game_dir: Option<PathBuf>,
    pub launcher: Option<&'static str>,
    pub launcher_source: Option<&'static str>,
    pub profile_file: Option<PathBuf>,
    pub launch_version: Option<String>,
    pub game_version: Option<String>,
    pub loader: Loader,
    pub loader_version: Option<String>,
    pub loader_version_source: Option<&'static str>,
    pub startup_log: Option<PathBuf>,
    #[serde(skip)]
    pub(super) class_log: Option<String>,
    pub correlation: Correlation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jcmd: Option<super::jcmd::Diagnostic>,
}

#[cfg(any(windows, test))]
fn from_args(pid: u32, started_at: DateTime<Utc>, args: &[String]) -> Option<Instance> {
    let mut iter = args.iter().skip(1);
    // Skip JVM options with separate operands before interpreting the main class.
    let mut user_dir = None;
    let mut natives = None;
    let mut class_log = None;
    let mut class_log_count = 0;
    let main = loop {
        let arg = iter.next()?;
        if !arg.starts_with('-') {
            break arg.as_str();
        }
        match arg.as_str() {
            "-cp"
            | "-classpath"
            | "--class-path"
            | "-p"
            | "--module-path"
            | "--upgrade-module-path"
            | "--add-opens"
            | "--add-exports"
            | "--add-reads"
            | "--add-modules"
            | "--limit-modules" => {
                iter.next()?;
            }
            "-jar" | "-m" | "--module" => return None,
            _ => {
                if let Some(log) = super::classlogs::from_java_option(arg) {
                    class_log = Some(log.to_owned());
                    class_log_count += 1;
                }
                if let Some(value) = arg.strip_prefix("-Duser.dir=") {
                    user_dir = Some(value);
                }
                if let Some(value) = arg.strip_prefix("-Djava.library.path=") {
                    natives = Some(value);
                }
            }
        }
    };
    let mut flags = HashMap::<&str, Option<&str>>::new();
    while let Some(arg) = iter.next() {
        let Some(flag) = arg.strip_prefix("--") else {
            continue;
        };
        let (key, inline) = flag
            .split_once('=')
            .map_or((flag, None), |(k, v)| (k, Some(v)));
        // Credentials can occur among other launcher parameters. Skip their values
        // without echoing them or interpreting them as another argument.
        if matches!(
            key,
            "accessToken"
                | "clientId"
                | "xuid"
                | "username"
                | "uuid"
                | "userProperties"
                | "profileProperties"
                | "session"
                | "proxyPass"
                | "proxyUser"
        ) {
            if inline.is_none() {
                iter.next();
            }
            continue;
        }
        if matches!(
            key,
            "gameDir"
                | "version"
                | "assetsDir"
                | "assetIndex"
                | "launchTarget"
                | "tweakClass"
                | "fml.mcVersion"
                | "fml.forgeVersion"
                | "fml.neoForgeVersion"
        ) {
            let value = inline.or_else(|| iter.next().map(String::as_str));
            flags
                .entry(key)
                .and_modify(|existing| *existing = None)
                .or_insert(value);
        }
    }
    let flag = |key| flags.get(key).copied().flatten();
    let loader = match main {
        "net.minecraft.client.main.Main" | "net.minecraft.client.Minecraft" => Loader::Vanilla,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
        | "net.fabricmc.loader.launch.knot.KnotClient" => Loader::Fabric,
        "org.quiltmc.loader.impl.launch.knot.KnotClient" => Loader::Quilt,
        "net.neoforged.fml.startup.Client" => Loader::NeoForge,
        "net.minecraft.launchwrapper.Launch"
            if matches!(
                flag("tweakClass"),
                Some(
                    "cpw.mods.fml.common.launcher.FMLTweaker"
                        | "net.minecraftforge.fml.common.launcher.FMLTweaker"
                )
            ) =>
        {
            Loader::Forge
        }
        "cpw.mods.modlauncher.Launcher" | "cpw.mods.bootstraplauncher.BootstrapLauncher" => {
            match flag("launchTarget") {
                Some("forgeclient" | "fmlclient" | "forge_client" | "fml_client") => {
                    if flag("fml.neoForgeVersion").is_some() {
                        Loader::NeoForge
                    } else {
                        Loader::Forge
                    }
                }
                Some("neoforgeclient" | "neoforge_client") => Loader::NeoForge,
                _ => return None,
            }
        }
        "org.prismlauncher.EntryPoint" | "org.multimc.EntryPoint" => Loader::Unknown,
        _ if flag("version").and_then(safe_version).is_some()
            && flag("assetIndex").and_then(safe_version).is_some()
            && flag("assetsDir").is_some_and(|dir| paths::local_path(Path::new(dir)))
            && flag("gameDir").is_some_and(|dir| paths::game_markers(Path::new(dir))) =>
        {
            Loader::Unknown
        }
        _ => return None,
    };
    let launcher = match main {
        "org.prismlauncher.EntryPoint" => Some("Prism Launcher"),
        "org.multimc.EntryPoint" => Some("MultiMC"),
        _ => None,
    };
    let game_dir = if flags.contains_key("gameDir") {
        flag("gameDir")
            .map(PathBuf::from)
            .filter(|path| paths::local_path(path))
    } else {
        user_dir
            .map(PathBuf::from)
            .filter(|path| paths::local_path(path))
            .or_else(|| {
                // Prism and MultiMC can pass game arguments to their Java wrapper via stdin.
                // The instance-local natives path is useful only if the layout is unambiguous.
                if loader != Loader::Unknown {
                    return None;
                }
                let natives = Path::new(natives?);
                if !paths::local_path(natives) || natives.file_name()?.to_str()? != "natives" {
                    return None;
                }
                let base = natives.parent()?;
                let mut candidates = [".minecraft", "minecraft"]
                    .into_iter()
                    .map(|name| base.join(name))
                    .filter(|candidate| paths::safe_directory(candidate).is_ok());
                let unique = candidates.next()?;
                candidates.next().is_none().then_some(unique)
            })
    };
    let launch_version = flag("version").and_then(safe_version).map(str::to_owned);
    let game_version = flag("fml.mcVersion")
        .and_then(safe_version)
        .map(str::to_owned)
        .or_else(|| {
            if loader == Loader::Vanilla {
                launch_version
                    .as_deref()
                    .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
                    .map(str::to_owned)
            } else {
                None
            }
        });
    let loader_version = match loader {
        Loader::Forge => flag("fml.forgeVersion"),
        Loader::NeoForge => flag("fml.neoForgeVersion"),
        _ => None,
    }
    .and_then(safe_version)
    .map(str::to_owned);
    Some(Instance {
        pid,
        started_at,
        game_dir,
        launcher,
        launcher_source: launcher.map(|_| "entrypoint"),
        profile_file: None,
        launch_version,
        game_version,
        loader,
        loader_version_source: loader_version.as_ref().map(|_| "argumentos"),
        loader_version,
        startup_log: None,
        class_log: class_log.filter(|_| class_log_count == 1),
        correlation: Correlation::DirectoryUnavailable,
        jcmd: None,
    })
}

fn safe_version(value: &str) -> Option<&str> {
    (!value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".+_~-".contains(&byte)))
    .then_some(value)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use anyhow::{Result, bail};
    use serde::Deserialize;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};
    use wmi::WMIConnection;

    fn creation_time(value: &str) -> Option<DateTime<Utc>> {
        if value.len() != 25 || !value.is_ascii() {
            return None;
        }
        let (stamp, offset) = value.split_at(21);
        if !offset.starts_with(['+', '-']) {
            return None;
        }
        let minutes = offset.parse::<i32>().ok()?;
        let offset = chrono::FixedOffset::east_opt(minutes.checked_mul(60)?)?;
        // DMTF stores six fractional digits as microseconds.
        chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d%H%M%S%.6f")
            .ok()?
            .and_local_timezone(offset)
            .single()
            .map(|time| time.to_utc())
    }

    #[test]
    fn dmtf_keeps_the_creation_microseconds() {
        let time = creation_time("20261128133551.277999+060").unwrap();
        assert_eq!(time.to_rfc3339(), "2026-11-28T12:35:51.277999+00:00");
        assert!(creation_time("20261128133551.277999+***").is_none());
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Row {
        process_id: u32,
        parent_process_id: u32,
        creation_date: Option<String>,
        command_line: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct ProcessIdentity {
        process_id: u32,
        creation_date: Option<String>,
    }

    fn split_command(command: &str) -> Option<Vec<String>> {
        if command.is_empty() || command.len() > 131_068 || command.contains('\0') {
            return None;
        }
        let input: Vec<u16> = command.encode_utf16().chain([0]).collect();
        let mut count = 0;
        // CommandLineToArgvW owns one allocation containing both pointers and arguments.
        let args = unsafe { CommandLineToArgvW(input.as_ptr(), &mut count) };
        if args.is_null() {
            return None;
        }
        let result = if (1..=2048).contains(&count) {
            let pointers = unsafe { std::slice::from_raw_parts(args, count as usize) };
            pointers
                .iter()
                .map(|&arg| {
                    let mut len = 0;
                    unsafe {
                        while *arg.add(len) != 0 {
                            len += 1;
                        }
                        String::from_utf16(std::slice::from_raw_parts(arg, len)).ok()
                    }
                })
                .collect()
        } else {
            None
        };
        unsafe { LocalFree(args.cast()) };
        result
    }

    pub(super) fn query(state: &mut ScanState<'_>) -> Vec<Instance> {
        let result = bounded(state, || {
            let connection = WMIConnection::new()?;
            let mut instances = Vec::new();
            let mut inaccessible = 0;
            let mut capped = false;
            let mut parents = HashMap::new();
            for (index, entry) in connection
                .exec_query(
                    "SELECT ProcessId, ParentProcessId, CreationDate, CommandLine FROM Win32_Process \
                 WHERE Name='java.exe' OR Name='javaw.exe'",
                )?
                .enumerate()
            {
                if index >= MAX_JAVA_PROCESSES {
                    capped = true;
                    break;
                }
                let row: Row = match entry.and_then(|entry| entry.into_desr()) {
                    Ok(row) => row,
                    Err(_) => {
                        inaccessible += 1;
                        continue;
                    }
                };
                let (Some(start), Some(args)) = (
                    row.creation_date.as_deref().and_then(creation_time),
                    row.command_line.as_deref().and_then(split_command),
                ) else {
                    inaccessible += 1;
                    continue;
                };
                if let Some(instance) = from_args(row.process_id, start, &args) {
                    parents.insert(instance.pid, row.parent_process_id);
                    instances.push(instance);
                } else if args.iter().any(|arg| arg.starts_with('@')) {
                    inaccessible += 1;
                }
            }
            add_parent_launchers(&connection, &mut instances, &parents);
            Ok((instances, inaccessible, capped))
        });
        match result {
            Ok((mut instances, inaccessible, capped)) => {
                instances.sort_by_key(|instance| instance.pid);
                if inaccessible > 0 || capped {
                    // A previously unseen JVM may share the directory of a visible one.
                    state.runtime_inventory_complete = false;
                    state.warn(None, "procesos_java_parciales", format!(
                        "Cobertura de JVM parcial. {inaccessible} sin argumentos accesibles o interpretables. Límite de consulta alcanzado: {}.",
                        if capped { "sí" } else { "no" }
                    ));
                }
                instances
            }
            Err(_) => {
                state.runtime_inventory_complete = false;
                state.warn(
                    None,
                    "procesos_java_omitidos",
                    "No se pudo completar la consulta local de procesos Java a Windows.",
                );
                Vec::new()
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct ParentRow {
        process_id: u32,
        creation_date: Option<String>,
        name: String,
        executable_path: Option<String>,
    }

    fn add_parent_launchers(
        connection: &WMIConnection,
        instances: &mut [Instance],
        parents: &HashMap<u32, u32>,
    ) {
        let filter = parents
            .values()
            .filter(|&&pid| pid > 0)
            .map(|pid| format!("ProcessId={pid}"))
            .collect::<Vec<_>>()
            .join(" OR ");
        if filter.is_empty() {
            return;
        }
        let Ok(rows) = connection.raw_query::<ParentRow>(format!(
            "SELECT ProcessId, CreationDate, Name, ExecutablePath FROM Win32_Process WHERE {filter}"
        )) else {
            return;
        };
        let rows: HashMap<_, _> = rows.into_iter().map(|row| (row.process_id, row)).collect();
        for instance in instances
            .iter_mut()
            .filter(|instance| instance.launcher.is_none())
        {
            let Some(parent) = parents.get(&instance.pid).and_then(|pid| rows.get(pid)) else {
                continue;
            };
            if parent
                .creation_date
                .as_deref()
                .and_then(creation_time)
                .is_none_or(|time| time > instance.started_at)
            {
                continue;
            }
            instance.launcher = match parent.name.to_ascii_lowercase().as_str() {
                "minecraftlauncher.exe" => Some("Minecraft Launcher"),
                "prismlauncher.exe" => Some("Prism Launcher"),
                "multimc.exe" => Some("MultiMC"),
                "tlauncher.exe" => Some("TLauncher"),
                "sklauncher.exe" => Some("SKlauncher"),
                "lunar client.exe" => Some("Lunar Client"),
                "feather launcher.exe" => Some("Feather"),
                "dawn launcher.exe" => Some("Dawn"),
                _ => parent
                    .executable_path
                    .as_deref()
                    .and_then(|path| paths::launcher_from_path(Path::new(path))),
            };
            instance.launcher_source = instance.launcher.map(|_| "parent_process");
        }
    }

    pub(super) fn recheck(
        instances: &[Instance],
        state: &mut ScanState<'_>,
    ) -> Option<HashMap<u32, DateTime<Utc>>> {
        let filter = instances
            .iter()
            .map(|instance| format!("ProcessId={}", instance.pid))
            .collect::<Vec<_>>()
            .join(" OR ");
        bounded(state, move || {
            let connection = WMIConnection::new()?;
            let rows: Vec<ProcessIdentity> = connection.raw_query(format!(
                "SELECT ProcessId, CreationDate FROM Win32_Process WHERE {filter}"
            ))?;
            rows.into_iter()
                .map(
                    |row| match row.creation_date.as_deref().and_then(creation_time) {
                        Some(started_at) => Ok((row.process_id, started_at)),
                        None => bail!("Windows no devolvió la fecha de inicio"),
                    },
                )
                .collect()
        })
        .ok()
    }

    fn bounded<T: Send + 'static>(
        state: &mut ScanState<'_>,
        query: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("ezcatch-wmi".into())
            .spawn(move || {
                let _ = sender.send(query());
            })?;
        let deadline = (Instant::now() + Duration::from_secs(4)).min(state.deadline);
        while !state.stop() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            match receiver.recv_timeout(Duration::from_millis(80).min(remaining)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        bail!("consulta de procesos incompleta")
    }
}

pub(super) fn discover(state: &mut ScanState<'_>) -> Vec<Instance> {
    #[cfg(windows)]
    {
        windows::query(state)
    }
    #[cfg(not(windows))]
    {
        state.warn(
            None,
            "procesos_java_omitidos",
            "La correlación de procesos está disponible en Windows.",
        );
        Vec::new()
    }
}

fn read_launcher_profile(instance: &mut Instance, game_dir: &Path) {
    if !matches!(instance.launcher, Some("Prism Launcher" | "MultiMC"))
        || !game_dir
            .file_name()
            .is_some_and(|name| name == "minecraft" || name == ".minecraft")
    {
        return;
    }
    let Some(base) = game_dir.parent() else {
        return;
    };
    let path = base.join("mmc-pack.json");
    let Ok(bytes) =
        paths::open_regular(&path).and_then(|file| crate::bounded_read(file, 256 * 1024))
    else {
        return;
    };
    let Ok(doc) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(components) = doc["components"].as_array() else {
        return;
    };
    let version = |uid: &str| {
        let mut values = components
            .iter()
            .filter(|item| item["uid"].as_str() == Some(uid));
        let unique = values.next()?;
        if values.next().is_some() {
            return None;
        }
        unique["version"].as_str().and_then(safe_version)
    };
    let loaders: Vec<_> = [
        ("net.fabricmc.fabric-loader", Loader::Fabric),
        ("org.quiltmc.quilt-loader", Loader::Quilt),
        ("net.minecraftforge", Loader::Forge),
        ("net.neoforged", Loader::NeoForge),
    ]
    .into_iter()
    .filter_map(|(uid, loader)| Some((loader, version(uid)?)))
    .collect();
    if let Some(game) = version("net.minecraft") {
        instance.game_version.get_or_insert_with(|| game.to_owned());
        instance.profile_file = Some(path);
        if let [(loader, version)] = loaders.as_slice() {
            instance.loader = *loader;
            instance.loader_version = Some((*version).to_owned());
            instance.loader_version_source = Some("perfil");
        }
    }
}

fn normalized_directory(path: &Path) -> Option<PathBuf> {
    paths::safe_directory(path).ok()?;
    let canonical = std::fs::canonicalize(path).ok()?;
    #[cfg(windows)]
    let canonical = canonical
        .to_str()?
        .strip_prefix(r"\\?\")
        .map(PathBuf::from)?;
    paths::local_path(&canonical).then_some(canonical)
}

pub(super) fn prepare(
    instances: &mut [Instance],
    roots: &mut Vec<Root>,
    rules: &[CompiledRule],
    profile: super::Profile,
    state: &mut ScanState<'_>,
) {
    for instance in instances.iter_mut() {
        if let Some(canonical) = instance.game_dir.as_deref().and_then(normalized_directory) {
            instance.game_dir = Some(canonical);
        }
    }
    let mut directories = HashMap::new();
    for folder in instances
        .iter()
        .filter_map(|instance| instance.game_dir.as_deref())
    {
        *directories.entry(path_key(folder)).or_insert(0) += 1;
    }
    let log_rules: Vec<_> = rules
        .iter()
        .filter(|rule| {
            rule.rule.category == Category::LogPattern
                && rule.rule.locations.contains(&Location::MinecraftLogs)
        })
        .collect();
    for instance in instances {
        if state.stop() {
            break;
        }
        let Some(folder) = instance.game_dir.clone() else {
            state.warn(
                None,
                "carpeta_pid_desconocida",
                format!("PID {} sin carpeta de juego identificada.", instance.pid),
            );
            continue;
        };
        if let Err(error) = paths::safe_directory(&folder) {
            state.warn(Some(&folder), "carpeta_pid_omitida", error.to_string());
            continue;
        }
        if !paths::game_markers(&folder) {
            state.warn(
                Some(&folder),
                "carpeta_pid_sin_marcadores",
                format!(
                    "La carpeta indicada por el PID {} no contiene marcadores de Minecraft.",
                    instance.pid
                ),
            );
            continue;
        }
        if instance.launcher.is_none() {
            instance.launcher = paths::launcher_from_path(&folder);
            instance.launcher_source = instance.launcher.map(|_| "directory");
        }
        read_launcher_profile(instance, &folder);
        paths::add(roots, folder.clone(), Kind::Minecraft, true, state);
        if directories.get(&path_key(&folder)) != Some(&1) {
            instance.correlation = Correlation::DirectoryShared;
            continue;
        }
        instance.correlation = Correlation::StartupUnavailable;
        if !state.runtime_inventory_complete {
            continue;
        }
        let logs = folder.join("logs");
        if paths::safe_directory(&logs).is_err() {
            continue;
        }
        let path = logs.join("latest.log");
        let file = match paths::open_regular(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                state.warn(Some(&path), "log_activo_omitido", error.to_string());
                continue;
            }
        };
        let Ok(meta) = file.metadata() else {
            continue;
        };
        let modified = meta.modified().ok().map(DateTime::from);
        if !fresh_log(modified, instance.started_at) {
            continue;
        }
        let item = Item {
            path: Some(&path),
            name: "latest.log",
            kind: Artifact::File,
            modified,
        };
        let context = match_startup(&file, instance, state);
        if let Some(startup) = context {
            if let Some(version) = startup.game_version {
                instance.game_version = Some(version);
            }
            if startup.loader != Loader::NeoForge || instance.loader_version.is_none() {
                instance.loader_version = Some(startup.loader_version);
                instance.loader_version_source = Some(if startup.loader == Loader::NeoForge {
                    "FancyModLoader"
                } else {
                    "registro"
                });
            }
            instance.loader = startup.loader;
            instance.startup_log = Some(path.clone());
            instance.correlation = Correlation::StartupMatched;
            if profile == super::Profile::Basic {
                state.files += 1;
            }
            state.reviewed_startup_logs.insert(path_key(&path));
            logs::read_log(
                &item,
                meta.len(),
                &log_rules,
                state,
                file,
                Some(ActiveLog {
                    pid: instance.pid,
                    loader: startup.loader,
                    startup_line: startup.line,
                    started_at: instance.started_at,
                }),
            );
        }
    }
}

fn fresh_log(modified: Option<DateTime<Utc>>, started_at: DateTime<Utc>) -> bool {
    modified.is_some_and(|modified| modified >= started_at)
}

pub(super) struct ActiveLog {
    pub pid: u32,
    pub loader: Loader,
    pub startup_line: usize,
    started_at: DateTime<Utc>,
}

impl ActiveLog {
    pub(super) fn matches_time(&self, log: &str) -> bool {
        logs::log_time(log)
            .and_then(|time| NaiveTime::parse_from_str(&time, "%H:%M:%S").ok())
            .is_some_and(|time| startup_time(self.started_at, time))
    }
}

struct Startup {
    line: usize,
    loader: Loader,
    game_version: Option<String>,
    loader_version: String,
}

fn match_startup(file: &File, instance: &Instance, state: &mut ScanState<'_>) -> Option<Startup> {
    use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
    let mut file = file;
    let mut reader = BufReader::new(file.take(128 * 1024));
    let mut buffer = Vec::new();
    let found = (1..=160)
        .find_map(|line| {
            if state.stop() {
                return Some(None);
            }
            buffer.clear();
            if (&mut reader)
                .take(logs::MAX_LOG_LINE + 1)
                .read_until(b'\n', &mut buffer)
                .ok()?
                == 0
            {
                return Some(None);
            }
            if !buffer.ends_with(b"\n") || buffer.len() as u64 > logs::MAX_LOG_LINE {
                return Some(None);
            }
            let text = std::str::from_utf8(&buffer)
                .ok()?
                .trim_end_matches(['\r', '\n']);
            let (loader, game_version, loader_version) = startup_header(text)?;
            let time = NaiveTime::parse_from_str(&logs::log_time(text)?, "%H:%M:%S").ok()?;
            Some(
                (matches!(instance.loader, Loader::Unknown) || instance.loader == loader)
                    .then_some(())
                    .filter(|_| {
                        instance
                            .game_version
                            .as_deref()
                            .is_none_or(|v| game_version.is_none_or(|game| v == game))
                    })
                    .filter(|_| startup_time(instance.started_at, time))
                    .map(|()| Startup {
                        line,
                        loader,
                        game_version: game_version.map(str::to_owned),
                        loader_version: loader_version.into(),
                    }),
            )
        })
        .flatten();
    // Use the same opened snapshot for both header validation and evidence.
    file.seek(SeekFrom::Start(0)).ok()?;
    found
}

fn startup_header(text: &str) -> Option<(Loader, Option<&str>, &str)> {
    let (_, thread) = text.split_once("] [")?;
    let (thread, line) = thread.split_once("/INFO]")?;
    let (logger, message) = if let Some(message) = line.strip_prefix(": ") {
        if message.starts_with("[FabricLoader") || message.starts_with("[QuiltLoader") {
            let (logger, message) = message.split_once("] ")?;
            (Some(logger.strip_prefix('[')?), message)
        } else {
            (None, message)
        }
    } else {
        let (logger, message) = line.strip_prefix(" [")?.split_once("]: ")?;
        (Some(logger), message)
    };
    if thread == "main" {
        if let Some((game, loader)) = message
            .strip_prefix("Loading Minecraft ")
            .and_then(|message| message.split_once(" with "))
        {
            let (loader, version) = if let Some(version) = loader.strip_prefix("Fabric Loader ") {
                (Loader::Fabric, version)
            } else {
                (Loader::Quilt, loader.strip_prefix("Quilt Loader ")?)
            };
            return Some((loader, Some(safe_version(game)?), safe_version(version)?));
        }
        if logger.is_some_and(|name| name.ends_with(".FMLLoader/"))
            && let Some((version, execution)) = message
                .strip_prefix("Starting FancyModLoader version ")
                .and_then(|value| value.split_once(" (CLIENT in "))
            && matches!(execution, "PROD)" | "DEV)")
        {
            return Some((Loader::NeoForge, None, safe_version(version)?));
        }
    }
    if (thread == "main" || thread.starts_with("modloading-worker-"))
        && logger.is_some_and(|name| name.ends_with(".ForgeMod/FORGEMOD"))
        && let Some((version, game)) = message
            .strip_prefix("Forge mod loading, version ")
            .and_then(|value| value.split_once(", for MC "))
    {
        let (game, _mapping) = game.split_once(" with MCP ")?;
        return Some((
            Loader::Forge,
            Some(safe_version(game)?),
            safe_version(version)?,
        ));
    }
    None
}

fn startup_time(started_at: DateTime<Utc>, log: NaiveTime) -> bool {
    let day = started_at.with_timezone(&Local).date_naive();
    [Some(day), day.succ_opt()]
        .into_iter()
        .flatten()
        .any(|date| {
            Local
                .from_local_datetime(&date.and_time(log))
                .single()
                .is_some_and(|time| {
                    let delta = time.timestamp() - started_at.timestamp();
                    (0..=MAX_STARTUP_SECONDS).contains(&delta)
                })
        })
}

pub(super) fn finalize(instances: &mut [Instance], state: &mut ScanState<'_>) {
    if instances.is_empty() {
        return;
    }
    let live = {
        #[cfg(windows)]
        {
            windows::recheck(instances, state)
        }
        #[cfg(not(windows))]
        {
            None
        }
    };
    finish_correlations(instances, state, live.as_ref());
}

fn finish_correlations(
    instances: &mut [Instance],
    state: &mut ScanState<'_>,
    live: Option<&HashMap<u32, DateTime<Utc>>>,
) {
    let mut correlated = HashSet::new();
    let mut active_dirs = Vec::new();
    for instance in instances {
        if live.is_none_or(|live| live.get(&instance.pid) != Some(&instance.started_at)) {
            instance.correlation = if live.is_some() {
                Correlation::ProcessEnded
            } else {
                Correlation::ProcessUnconfirmed
            };
            instance.startup_log = None;
            continue;
        }
        if instance.correlation == Correlation::StartupMatched {
            correlated.insert(instance.pid);
        }
        if instance.correlation != Correlation::DirectoryUnavailable
            && let Some(folder) = &instance.game_dir
        {
            active_dirs.push((instance.pid, path_key(folder)));
        }
    }
    for finding in state.findings.values_mut() {
        for record in &mut finding.evidence {
            if record.status == EvidenceStatus::ActiveStartup
                && record
                    .instance_pid
                    .is_none_or(|pid| !correlated.contains(&pid))
            {
                record.status = EvidenceStatus::Historical;
                record.instance_pid = None;
                record.limitation = model::LOG_LIMITATION;
            }
        }
        if let Some(path) = &finding.path
            && finding
                .evidence
                .iter()
                .any(|record| record.status == EvidenceStatus::Disk)
        {
            let key = path_key(path);
            let matching: Vec<_> = active_dirs
                .iter()
                .filter(|(_, root)| {
                    key.strip_prefix(root.trim_end_matches('/'))
                        .is_some_and(|rest| rest.starts_with('/'))
                })
                .collect();
            if let Some(deepest) = matching.iter().map(|(_, root)| root.len()).max() {
                finding.instance_pids = matching
                    .into_iter()
                    .filter(|(_, root)| root.len() == deepest)
                    .map(|(pid, _)| *pid)
                    .collect();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;
    use chrono::Duration;
    use std::fs;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    fn instance(pid: u32, loader: &str, folder: &Path, start: DateTime<Utc>) -> Instance {
        let args = [
            "javaw.exe",
            "-cp",
            "libraries with spaces",
            loader,
            "--gameDir",
            folder.to_str().unwrap(),
            "--version",
            "some-launch-profile",
            "--accessToken",
            "SYNTHETIC-TOKEN",
            "--username",
            "synthetic-user",
        ]
        .map(str::to_owned);
        from_args(pid, start, &args).unwrap()
    }

    #[test]
    fn alternative_launcher_keeps_explicit_game_directory() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join(".tlauncher").join("instance");
        let assets = root.path().join("shared assets");
        std::fs::create_dir_all(game.join("mods")).unwrap();
        let args = vec![
            "javaw.exe".to_owned(),
            "custom.bootstrap.Client".to_owned(),
            "--gameDir".to_owned(),
            game.display().to_string(),
            "--assetsDir".to_owned(),
            assets.display().to_string(),
            "--assetIndex".to_owned(),
            "25".to_owned(),
            "--version".to_owned(),
            "custom-profile".to_owned(),
        ];
        let instance = from_args(42, Utc::now(), &args).unwrap();
        assert_eq!(instance.game_dir.as_deref(), Some(game.as_path()));
        assert_eq!(paths::launcher_from_path(&game), Some("TLauncher"));
        assert_eq!(
            paths::launcher_from_path(&root.path().join(".minecraft")),
            None
        );
        assert!(from_args(42, Utc::now(), &args[..4]).is_none());
    }

    #[test]
    fn process_arguments_require_a_known_minecraft_entrypoint_and_exclude_secrets() {
        let temp = tempfile::tempdir().unwrap();
        let start = Utc::now();
        let result = instance(
            12,
            "net.fabricmc.loader.impl.launch.knot.KnotClient",
            temp.path(),
            start,
        );
        assert_eq!(result.loader, Loader::Fabric);
        assert_eq!(result.game_dir.as_deref(), Some(temp.path()));
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("SYNTHETIC-TOKEN"));
        assert!(!json.contains("synthetic-user"));
        assert!(!json.contains("libraries with spaces"));
        for main in [
            "other.java.Client",
            "net.minecraft.server.Main",
            "cpw.mods.bootstraplauncher.BootstrapLauncher",
        ] {
            let args = [
                "java.exe",
                main,
                "--gameDir",
                temp.path().to_str().unwrap(),
                "--launchTarget",
                "forgeserver",
            ]
            .map(str::to_owned);
            assert!(from_args(4, start, &args).is_none());
        }
        let args = [
            "javaw.exe",
            "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "--launchTarget",
            "forgeclient",
            "--fml.neoForgeVersion=20.4.2",
            "--fml.mcVersion",
            "1.20.4",
        ]
        .map(str::to_owned);
        let neo = from_args(18, start, &args).unwrap();
        assert_eq!(neo.loader, Loader::NeoForge);
        assert_eq!(neo.loader_version.as_deref(), Some("20.4.2"));
        assert_eq!(neo.game_version.as_deref(), Some("1.20.4"));
    }

    #[test]
    fn prism_profile_and_supported_forge_bootstrap_headers_use_trusted_shapes() {
        let temp = tempfile::tempdir().unwrap();
        let natives = temp.path().join("natives");
        let game = temp.path().join("minecraft");
        fs::create_dir(&natives).unwrap();
        fs::create_dir(&game).unwrap();
        let start = Utc::now();
        let args = [
            "javaw.exe".to_owned(),
            format!("-Djava.library.path={}", natives.display()),
            "org.prismlauncher.EntryPoint".to_owned(),
        ];
        let mut result = from_args(8, start, &args).unwrap();
        assert_eq!(result.game_dir.as_deref(), Some(game.as_path()));
        assert_eq!(result.launcher, Some("Prism Launcher"));
        fs::write(
            temp.path().join("mmc-pack.json"),
            br#"{"components":[
            {"uid":"net.minecraft","version":"1.20.1"},
            {"uid":"net.minecraftforge","version":"47.4.0"},
            {"uid":"unrelated","version":"SECRET-FIXTURE"}
        ]}"#,
        )
        .unwrap();
        read_launcher_profile(&mut result, &game);
        assert_eq!(result.game_version.as_deref(), Some("1.20.1"));
        assert_eq!(result.loader, Loader::Forge);
        assert_eq!(result.loader_version.as_deref(), Some("47.4.0"));
        assert_eq!(result.loader_version_source, Some("perfil"));
        assert!(
            !serde_json::to_string(&result)
                .unwrap()
                .contains("SECRET-FIXTURE")
        );
        assert_eq!(
            startup_header(
                "[20:15:01] [modloading-worker-0/INFO] [ne.mi.co.ForgeMod/FORGEMOD]: Forge mod loading, version 47.4.0, for MC 1.20.1 with MCP 20230612.114412"
            ),
            Some((Loader::Forge, Some("1.20.1"), "47.4.0"))
        );
        assert_eq!(
            startup_header(
                "[20:15:01] [main/INFO] [ne.ne.fm.lo.FMLLoader/]: Starting FancyModLoader version 10.0.36 (CLIENT in PROD)"
            ),
            Some((Loader::NeoForge, None, "10.0.36"))
        );
        assert_eq!(
            startup_header(
                "[20:15:01] [main/INFO] [ne.ne.fm.lo.FMLLoader/]: Starting FancyModLoader version 10.0.36 (DEDICATED_SERVER in PROD)"
            ),
            None
        );
    }

    #[test]
    fn separate_instances_get_their_own_startup_evidence_and_ignore_stale_or_shared_logs() {
        let temp = tempfile::tempdir().unwrap();
        let start = Utc::now() - Duration::seconds(10);
        let time = |date: DateTime<Utc>| date.with_timezone(&Local).format("%H:%M:%S").to_string();
        let current = time(start + Duration::seconds(3));
        let old = time(start - Duration::hours(1));
        let make_fixture = |name: &str, log: String| {
            let root = temp.path().join(name);
            fs::create_dir_all(root.join("logs")).unwrap();
            fs::write(root.join("logs/latest.log"), log).unwrap();
            root
        };
        let fabric_log = |clock: &str| {
            format!(
                "[{clock}] [main/INFO]: Loading Minecraft 1.21.11 with Fabric Loader 0.18.2\n\
             [{clock}] [main/INFO]: Loading 1 mod:\n\t- meteor-client 1.0.0\n"
            )
        };
        let one = make_fixture("fabric profile", fabric_log(&current));
        let two = make_fixture(
            "quilt profile",
            format!(
                "[{current}] [main/INFO]: Loading Minecraft 1.19 with Quilt Loader 0.23.1\n\
             [{current}] [main/INFO]: Loading 1 mod:\n\
             | Index | Mod | ID | Version | Type | File Hash (SHA-1) | File(s) |\n\
             |------:|-----|----|---------|------|-------------------|---------|\n\
             | 0 | Wurst Client | wurst | 7.1 | Fabric | abc | <mods>/renamed.jar |\n\
             |------:|-----|----|---------|------|-------------------|---------|\n"
            ),
        );
        let stale = make_fixture("stale profile", fabric_log(&old));
        let shared = make_fixture("shared profile", fabric_log(&current));
        let a = "net.fabricmc.loader.impl.launch.knot.KnotClient";
        let b = "org.quiltmc.loader.impl.launch.knot.KnotClient";
        let mut instances = [
            instance(1, a, &one, start),
            instance(2, b, &two, start),
            instance(3, a, &stale, start),
            instance(4, a, &shared, start),
            instance(5, b, &shared, start),
        ];
        let cancel = AtomicBool::new(false);
        let mut state =
            ScanState::new(&cancel, Instant::now() + std::time::Duration::from_secs(10));
        let dict =
            Dictionary::parse(include_bytes!("../../../../dictionary/dictionary.json")).unwrap();
        let mut roots = Vec::new();
        prepare(
            &mut instances,
            &mut roots,
            &dict.rules,
            super::super::Profile::Basic,
            &mut state,
        );
        assert_eq!(roots.len(), 4);
        assert_eq!(instances[0].correlation, Correlation::StartupMatched);
        assert_eq!(instances[1].correlation, Correlation::StartupMatched);
        assert_eq!(instances[2].correlation, Correlation::StartupUnavailable);
        assert_eq!(instances[3].correlation, Correlation::DirectoryShared);
        assert_eq!(instances[4].correlation, Correlation::DirectoryShared);
        assert_eq!(instances[0].game_version.as_deref(), Some("1.21.11"));
        assert_eq!(instances[1].game_version.as_deref(), Some("1.19"));
        // A Windows temp path may use a short name that canonicalization expands.
        let one_log = normalized_directory(&one).unwrap().join("logs/latest.log");
        let two_log = normalized_directory(&two).unwrap().join("logs/latest.log");
        assert_eq!(instances[0].startup_log.as_ref(), Some(&one_log));
        assert_eq!(instances[1].startup_log.as_ref(), Some(&two_log));
        let one_key = path_key(&one_log);
        let two_key = path_key(&two_log);
        assert!(
            state.findings[&one_key]
                .evidence
                .iter()
                .any(|e| e.status == EvidenceStatus::ActiveStartup && e.instance_pid == Some(1))
        );
        assert!(
            state.findings[&two_key]
                .evidence
                .iter()
                .any(|e| e.status == EvidenceStatus::ActiveStartup && e.instance_pid == Some(2))
        );
        assert_eq!(state.findings.len(), 2);

        // The second PID was reused for another process while scanning.
        let live = HashMap::from([
            (1, start),
            (2, start + Duration::seconds(3)),
            (3, start),
            (4, start),
            (5, start),
        ]);
        finish_correlations(&mut instances, &mut state, Some(&live));
        assert_eq!(instances[1].correlation, Correlation::ProcessEnded);
        assert!(instances[1].startup_log.is_none());
        assert!(
            state.findings[&two_key]
                .evidence
                .iter()
                .all(|e| e.status == EvidenceStatus::Historical && e.instance_pid.is_none())
        );
        assert!(
            state.findings[&one_key]
                .evidence
                .iter()
                .all(|e| e.status == EvidenceStatus::ActiveStartup && e.instance_pid == Some(1))
        );
        assert!(!fresh_log(Some(start - Duration::seconds(1)), start));
    }
}
