use super::{Options, Profile, ScanState};
use crate::bounded_read;
use serde::Deserialize;
use std::env;
use std::fs::{self, File, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Minecraft,
    Selected,
    Launcher,
    Prefetch,
    UserHome,
}

pub(super) struct Root {
    pub path: PathBuf,
    pub kind: Kind,
}

pub(super) fn roots(options: &Options, state: &mut ScanState) -> Vec<Root> {
    let mut roots = Vec::new();
    for path in &options.roots {
        add(&mut roots, path.clone(), Kind::Selected, true, state);
    }
    if !options.discover {
        return roots;
    }
    if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
        let vanilla = appdata.join(".minecraft");
        add(&mut roots, vanilla.clone(), Kind::Minecraft, false, state);
        for name in [
            "launcher_profiles.json",
            "launcher_profiles_microsoft_store.json",
        ] {
            let config = vanilla.join(name);
            match profile_paths(&config) {
                Ok(paths) => {
                    for path in paths {
                        add(&mut roots, path, Kind::Minecraft, true, state);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => state.warn(Some(&config), "perfiles_launcher", error.to_string()),
            }
        }
        for relative in [
            ".tlauncher",
            ".tlauncher/.minecraft",
            ".tlauncher/minecraft",
        ] {
            game_root(&mut roots, appdata.join(relative), state);
        }
        if options.profile != Profile::Basic {
            instances(&mut roots, &vanilla.join("instances"), state);
            for relative in [
                ".tlauncher/instances",
                ".feather/instances",
                ".dawn/instances",
            ] {
                instances(&mut roots, &appdata.join(relative), state);
            }
            for relative in [
                "PrismLauncher/instances",
                "MultiMC/instances",
                "ModrinthApp/profiles",
                "com.modrinth.theseus/profiles",
                "ATLauncher/instances",
            ] {
                instances(&mut roots, &appdata.join(relative), state);
            }
            for relative in ["Crystal-Launcher/instances", "GDLauncher/instances"] {
                instances(&mut roots, &appdata.join(relative), state);
            }
        }
    }
    if options.profile != Profile::Basic
        && let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from)
    {
        for relative in [
            ".lunarclient/offline",
            ".lunarclient/instances",
            ".feather/instances",
            ".dawn/instances",
        ] {
            instances(&mut roots, &home.join(relative), state);
        }
        for relative in [
            ".lunarclient/offline/multiver",
            ".feather/.minecraft",
            ".dawn/.minecraft",
        ] {
            game_root(&mut roots, home.join(relative), state);
        }
        instances(
            &mut roots,
            &home.join("curseforge/minecraft/Instances"),
            state,
        );
        add(
            &mut roots,
            home.join("Downloads"),
            Kind::Launcher,
            false,
            state,
        );
        add(&mut roots, home, Kind::UserHome, false, state);
    }
    if options.profile == Profile::Deep {
        if let Some(windows) = env::var_os("SystemRoot").map(PathBuf::from) {
            add(
                &mut roots,
                windows.join("Prefetch"),
                Kind::Prefetch,
                false,
                state,
            );
        }
        if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            add(&mut roots, local.join("Temp"), Kind::Launcher, false, state);
        }
    }
    roots
}

pub(super) fn merge_roots(roots: &mut Vec<Root>, other: Vec<Root>, state: &mut ScanState) {
    for root in other {
        if let Some(prior) = roots
            .iter_mut()
            .find(|prior| same_path(&prior.path, &root.path))
        {
            if root.kind == Kind::Selected {
                prior.kind = Kind::Selected;
            }
            continue;
        }
        if roots.len() >= 100 {
            state.warn_once(
                None,
                "limite_raices",
                "Se alcanzó el límite de 100 carpetas de inicio.",
            );
            break;
        }
        roots.push(root);
    }
}

pub(super) fn game_markers(folder: &Path) -> bool {
    safe_directory(folder).is_ok()
        && (["mods", "logs", "versions", "resourcepacks"]
            .iter()
            .any(|name| safe_directory(&folder.join(name)).is_ok())
            || open_regular(&folder.join("options.txt")).is_ok())
}

fn game_root(roots: &mut Vec<Root>, folder: PathBuf, state: &mut ScanState) {
    if game_markers(&folder) {
        add(roots, folder, Kind::Minecraft, false, state);
    }
}

pub(super) fn launcher_from_path(path: &Path) -> Option<&'static str> {
    path.iter()
        .filter_map(|part| part.to_str())
        .find_map(|part| match part.to_ascii_lowercase().as_str() {
            ".tlauncher" | "tlauncher" => Some("TLauncher"),
            "prismlauncher" => Some("Prism Launcher"),
            "multimc" => Some("MultiMC"),
            ".lunarclient" | "lunarclient" => Some("Lunar Client"),
            ".feather" | "featherlauncher" => Some("Feather"),
            ".dawn" | "dawnlauncher" => Some("Dawn"),
            "sklauncher" | "skprofiles" => Some("SKlauncher"),
            "modrinthapp" | "com.modrinth.theseus" => Some("Modrinth"),
            "curseforge" => Some("CurseForge"),
            "atlauncher" => Some("ATLauncher"),
            _ => None,
        })
}

pub(super) fn add(
    roots: &mut Vec<Root>,
    path: PathBuf,
    kind: Kind,
    required: bool,
    state: &mut ScanState,
) {
    if roots.len() >= 100 {
        state.warn_once(
            None,
            "limite_raices",
            "Se alcanzó el límite de 100 carpetas de inicio.",
        );
        return;
    }
    if roots.iter().any(|root| same_path(&root.path, &path)) {
        return;
    }
    match safe_directory(&path) {
        Ok(()) => roots.push(Root { path, kind }),
        Err(error) if !required && error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => state.warn(Some(&path), "carpeta_omitida", error.to_string()),
    }
}

#[cfg(windows)]
pub(super) fn same_path(left: &Path, right: &Path) -> bool {
    left.as_os_str() == right.as_os_str()
        || left
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
}

#[cfg(not(windows))]
pub(super) fn same_path(left: &Path, right: &Path) -> bool {
    left == right
}

fn instances(roots: &mut Vec<Root>, directory: &Path, state: &mut ScanState) {
    let entries = match safe_directory(directory).and_then(|()| fs::read_dir(directory)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            state.warn(Some(directory), "instancias_omitidas", error.to_string());
            return;
        }
    };
    for (index, entry) in entries.enumerate() {
        if index >= 100 {
            state.warn(
                Some(directory),
                "limite_instancias",
                "Solo se revisaron hasta 100 entradas.",
            );
            break;
        }
        let Ok(entry) = entry else {
            state.warn(
                Some(directory),
                "instancia_no_leida",
                "No se pudo enumerar una entrada.",
            );
            continue;
        };
        let path = entry.path();
        if entry.file_type().is_err() || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let instance = [".minecraft", "minecraft"]
            .into_iter()
            .map(|name| path.join(name))
            .find(|candidate| game_markers(candidate))
            .unwrap_or(path);
        game_root(roots, instance, state);
    }
}

#[derive(Deserialize)]
struct LauncherProfiles {
    profiles: std::collections::HashMap<String, LauncherProfile>,
}

#[derive(Deserialize)]
struct LauncherProfile {
    #[serde(rename = "gameDir")]
    game_dir: Option<PathBuf>,
}

fn profile_paths(path: &Path) -> io::Result<Vec<PathBuf>> {
    safe_directory(path.parent().expect("el perfil se ubica en un directorio"))?;
    let bytes = bounded_read(open_regular(path)?, 1024 * 1024)?;
    let document: LauncherProfiles = serde_json::from_slice(&bytes)?;
    let mut paths: Vec<_> = document
        .profiles
        .into_values()
        .filter_map(|profile| profile.game_dir)
        .collect();
    paths.sort();
    Ok(paths)
}

pub(super) fn local_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    path.components().all(|component| match component {
        Component::ParentDir | Component::CurDir => false,
        #[cfg(windows)]
        Component::Prefix(prefix) => matches!(prefix.kind(), std::path::Prefix::Disk(_)),
        #[cfg(windows)]
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            let base = name
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_uppercase();
            !name.contains([':', '\0'])
                && !name.ends_with([' ', '.'])
                && !matches!(
                    base.as_str(),
                    "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
                )
                && !((base.starts_with("COM") || base.starts_with("LPT"))
                    && base.get(3..).is_some_and(|suffix| {
                        matches!(
                            suffix,
                            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                        )
                    }))
        }
        _ => true,
    })
}

pub(super) fn safe_directory(path: &Path) -> io::Result<()> {
    if !local_path(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "se requiere una ruta local absoluta y normalizada",
        ));
    }
    let ancestors: Vec<_> = path.ancestors().collect();
    for directory in ancestors.into_iter().rev() {
        if !directory.has_root() {
            continue;
        }
        let meta = fs::symlink_metadata(directory)?;
        if is_link(&meta) || !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "ruta con enlace, punto de reanálisis o componente no válido",
            ));
        }
    }
    Ok(())
}

pub(super) fn is_link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

pub(super) fn open_regular(path: &Path) -> io::Result<File> {
    if !local_path(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "archivo fuera de una ruta local normalizada",
        ));
    }
    let meta = fs::symlink_metadata(path)?;
    if is_link(&meta) || !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no es un archivo ordinario",
        ));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if is_link(&meta) || !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "el archivo cambió durante la apertura",
        ));
    }
    Ok(file)
}

pub(super) fn path_key(path: &Path) -> String {
    let value = path.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        value.to_lowercase()
    } else {
        value
    }
}
