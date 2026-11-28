use crate::scan::{path_key, paths};
use std::collections::{BTreeSet, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows_sys::Win32::Security::WinTrust::*;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};

const MAX_DIRS: usize = 240;

pub(super) struct Java {
    pub version: String,
    pub major: u16,
    pub architecture: u16,
}

impl Java {
    pub fn from_executable(path: &Path) -> Option<Self> {
        if !paths::local_path(path) {
            return None;
        }
        let architecture = architecture(path)?;
        let home = path.parent()?.parent()?;
        let release = release_version(&home.join("release")).or_else(|| {
            (home.file_name()?.eq_ignore_ascii_case("jre"))
                .then(|| release_version(&home.parent().unwrap_or(home).join("release")))
                .flatten()
        });
        let version = release.or_else(|| product_version(path))?;
        let major = major(&version)?;
        Some(Self {
            version,
            major,
            architecture,
        })
    }
}

pub(super) struct Tool {
    pub exe: PathBuf,
    pub java: Java,
}

#[derive(Default)]
pub(super) struct Catalog {
    searched: bool,
    seen: HashSet<String>,
    tools: Vec<Tool>,
}

impl Catalog {
    pub fn find(&mut self, target: &Path, java: &Java, deadline: Instant) -> Result<&Tool, String> {
        self.add(target.with_file_name("jcmd.exe"));
        if !self.searched {
            self.searched = true;
            self.discover(deadline);
        }
        let adjacent = path_key(&target.with_file_name("jcmd.exe"));
        let mut compatible = self
            .tools
            .iter()
            .filter(|tool| {
                tool.java.major == java.major && tool.java.architecture == java.architecture
            })
            .collect::<Vec<_>>();
        compatible.sort_by_key(|tool| {
            (
                path_key(&tool.exe) != adjacent,
                tool.java.version != java.version,
            )
        });

        let mut untrusted = 0;
        for tool in compatible {
            if Instant::now() >= deadline {
                return Err("Se agotó el tiempo de búsqueda de un jcmd compatible.".into());
            }
            if trusted(&tool.exe) || launcher_runtime(tool) {
                return Ok(tool);
            }
            untrusted += 1;
        }
        if untrusted != 0 {
            return Err(format!(
                "Se encontraron {untrusted} jcmd compatibles sin firma verificable ni una instalación reconocida del launcher oficial."
            ));
        }
        let found: BTreeSet<_> = self
            .tools
            .iter()
            .map(|tool| {
                format!(
                    "Java {} {}",
                    tool.java.major,
                    arch_label(tool.java.architecture)
                )
            })
            .collect();
        if found.is_empty() {
            Err(format!(
                "No se encontró jcmd.exe en los JDK instalados o configurados. Se requiere Java {} {}.",
                java.major,
                arch_label(java.architecture)
            ))
        } else {
            Err(format!(
                "Se requiere jcmd de Java {} {}. Herramientas detectadas: {}.",
                java.major,
                arch_label(java.architecture),
                found.into_iter().collect::<Vec<_>>().join(", ")
            ))
        }
    }

    fn add(&mut self, exe: PathBuf) {
        if exe
            .parent()
            .is_none_or(|bin| paths::safe_directory(bin).is_err())
            || paths::open_regular(&exe).is_err()
        {
            return;
        }
        let key = path_key(&exe);
        if self.seen.insert(key)
            && let Some(java) = Java::from_executable(&exe)
            && exe.with_file_name("java.exe").is_file()
        {
            self.tools.push(Tool { exe, java });
        }
    }

    fn discover(&mut self, deadline: Instant) {
        const VENDORS: [&str; 13] = [
            "Java",
            "Eclipse Adoptium",
            "AdoptOpenJDK",
            "Microsoft",
            "Zulu",
            "Azul Systems",
            "BellSoft",
            "Amazon Corretto",
            "Semeru",
            "RedHat",
            "OpenJDK",
            "Oracle",
            "jdk",
        ];
        for key in ["JAVA_HOME", "JDK_HOME"] {
            if let Some(home) = std::env::var_os(key) {
                self.add(PathBuf::from(home).join("bin/jcmd.exe"));
            }
        }
        if let Some(path) = std::env::var_os("PATH") {
            for bin in std::env::split_paths(&path).take(64) {
                if Instant::now() >= deadline {
                    return;
                }
                self.add(bin.join("jcmd.exe"));
            }
        }
        let mut roots = Vec::new();
        for key in [
            "ProgramW6432",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "LOCALAPPDATA",
        ] {
            if let Some(prefix) = std::env::var_os(key).map(PathBuf::from) {
                for vendor in VENDORS {
                    roots.push(prefix.join(vendor));
                    if key == "LOCALAPPDATA" {
                        roots.push(prefix.join("Programs").join(vendor));
                    }
                }
            }
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            roots.extend([".jdks", ".jabba/jdk", "scoop/apps"].map(|name| profile.join(name)));
        }
        let mut seen = HashSet::new();
        let mut remaining = MAX_DIRS;
        for root in launcher_roots() {
            self.visit(&root, 3, &mut remaining, &mut seen, deadline);
        }
        for root in roots {
            self.visit(&root, 2, &mut remaining, &mut seen, deadline);
        }
    }

    fn visit(
        &mut self,
        directory: &Path,
        depth: u8,
        remaining: &mut usize,
        seen: &mut HashSet<String>,
        deadline: Instant,
    ) {
        if *remaining == 0
            || Instant::now() >= deadline
            || !paths::local_path(directory)
            || !seen.insert(path_key(directory))
            || paths::safe_directory(directory).is_err()
        {
            return;
        }
        *remaining -= 1;
        self.add(directory.join("bin/jcmd.exe"));
        if depth != 0
            && let Ok(children) = std::fs::read_dir(directory)
        {
            for entry in children.take(64).flatten() {
                if *remaining == 0 || Instant::now() >= deadline {
                    break;
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    self.visit(&entry.path(), depth - 1, remaining, seen, deadline);
                }
            }
        }
    }
}

fn launcher_roots() -> impl Iterator<Item = PathBuf> {
    [
        ("APPDATA", ".minecraft/runtime"),
        (
            "LOCALAPPDATA",
            "Packages/Microsoft.4297127D64EC6_8wekyb3d8bbwe/LocalCache/Local/runtime",
        ),
    ]
    .into_iter()
    .filter_map(|(var, relative)| Some(PathBuf::from(std::env::var_os(var)?).join(relative)))
}

fn launcher_runtime(tool: &Tool) -> bool {
    // The official launcher also installs unsigned JDKs. Recognize only its
    // component/platform/component/bin layout and its own inventory records.
    let Some(home) = tool.exe.parent().and_then(Path::parent) else {
        return false;
    };
    let Some(platform) = home.parent() else {
        return false;
    };
    let Some(component) = platform.parent() else {
        return false;
    };
    let Some(root) = component.parent() else {
        return false;
    };
    let Some(name) = component.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if home.file_name() != component.file_name()
        || !name.starts_with("java-runtime-")
        || !platform.file_name().is_some_and(|name| {
            matches!(
                name.to_str(),
                Some("windows-x64" | "windows-x86" | "windows-arm64")
            )
        })
        || !launcher_roots().any(|candidate| path_key(&candidate) == path_key(root))
    {
        return false;
    }
    let read_text = |path: &Path, max| {
        let file = paths::open_regular(path).ok()?;
        let bytes = crate::bounded_read(file, max).ok()?;
        String::from_utf8(bytes).ok()
    };
    read_text(&platform.join(".version"), 256).and_then(|version| major(version.trim()))
        == Some(tool.java.major)
        && read_text(&platform.join(format!("{name}.sha1")), 256 * 1024).is_some_and(|entries| {
            ["bin/java.exe", "bin/javaw.exe", "bin/jcmd.exe"]
                .iter()
                .all(|name| {
                    entries
                        .lines()
                        .any(|row| row.split_ascii_whitespace().next() == Some(name))
                })
        })
}

pub(super) fn major(version: &str) -> Option<u16> {
    if version.is_empty()
        || version.len() > 80
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    {
        return None;
    }
    let version = version.strip_prefix("1.").unwrap_or(version);
    let major = version.split(['.', '_', '+', '-']).next()?.parse().ok()?;
    (8..100).contains(&major).then_some(major)
}

fn release_version(path: &Path) -> Option<String> {
    let file = paths::open_regular(path).ok()?;
    let bytes = crate::bounded_read(file, 32 * 1024).ok()?;
    let contents = std::str::from_utf8(&bytes).ok()?;
    let get = |key: &str| {
        contents.lines().find_map(|line| {
            line.strip_prefix(key)?
                .trim()
                .strip_prefix('"')?
                .strip_suffix('"')
        })
    };
    let version = get("JAVA_RUNTIME_VERSION=").or_else(|| get("JAVA_VERSION="))?;
    major(version)?;
    Some(version.to_owned())
}

fn architecture(path: &Path) -> Option<u16> {
    let mut file = paths::open_regular(path).ok()?;
    let mut dos_header = [0; 64];
    file.read_exact(&mut dos_header).ok()?;
    if &dos_header[..2] != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(dos_header[60..64].try_into().ok()?);
    if !(64..=1_048_576).contains(&offset) {
        return None;
    }
    file.seek(SeekFrom::Start(u64::from(offset))).ok()?;
    let mut header = [0; 6];
    file.read_exact(&mut header).ok()?;
    if &header[..4] != b"PE\0\0" {
        return None;
    }
    let machine = u16::from_le_bytes(header[4..6].try_into().ok()?);
    matches!(machine, 0x8664 | 0x014c | 0xaa64).then_some(machine)
}

fn arch_label(machine: u16) -> &'static str {
    match machine {
        0x8664 => "x64",
        0x014c => "x86",
        0xaa64 => "ARM64",
        _ => "arquitectura desconocida",
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn product_version(path: &Path) -> Option<String> {
    let path = wide(path);
    let mut ignored = 0;
    // The Windows version resource is read without executing the Java launcher.
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), &mut ignored) };
    if !(1..=128 * 1024).contains(&size) {
        return None;
    }
    let mut data = vec![0_u32; (size as usize).div_ceil(4)];
    let contents = data.as_mut_ptr().cast();
    let mut info = std::ptr::null_mut();
    let mut length = 0;
    let root = [b'\\' as u16, 0];
    unsafe {
        if GetFileVersionInfoW(path.as_ptr(), 0, size, contents) == 0
            || VerQueryValueW(contents, root.as_ptr(), &mut info, &mut length) == 0
            || info.is_null()
            || (length as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        if info.dwSignature != 0xfeef04bd {
            return None;
        }
        let ms = info.dwProductVersionMS;
        let ls = info.dwProductVersionLS;
        let version = format!("{}.{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff);
        major(&version)?;
        Some(version)
    }
}

fn trusted(exe: &Path) -> bool {
    let path = wide(exe);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // Stateless verification with no UI and no network retrieval.
    unsafe {
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        ) == 0
    }
}
