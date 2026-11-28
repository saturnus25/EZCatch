use super::{Artifact, Correlation, Instance, Item, ScanState, content, modules, paths};
use crate::dictionary::ModuleIndex;
use chrono::{DateTime, Utc};
use std::collections::HashSet;
use std::io::{self, BufRead, BufReader, Read};
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_LINES: usize = 200_000;
const MAX_LINE: u64 = 2048;
const MAX_RESULTS: usize = 48;
const MAX_LOGS: usize = 8;

#[cfg(any(windows, test))]
pub(super) fn from_java_option(arg: &str) -> Option<&str> {
    let options = arg.strip_prefix("-Xlog:")?;
    let mut parts = options.split(':');
    if !matches!(parts.next()?, "class+load" | "class+load=info") {
        return None;
    }
    let output = parts.next()?.strip_prefix("file=")?;
    let filename = output
        .strip_prefix("logs/")
        .or_else(|| output.strip_prefix("logs\\"))?;
    if !(5..=130).contains(&filename.len())
        || !filename.ends_with(".log")
        || filename.split("%p").any(|part| {
            !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        || !filename.contains("%p")
    {
        return None;
    }
    let decorators = parts.next()?;
    (decorators == "utctime,uptimemillis,pid,level,tags").then_some(filename)
}

pub(super) fn scan(instances: &[Instance], index: &ModuleIndex, state: &mut ScanState<'_>) {
    if index.is_empty() {
        state.warn(
            None,
            "jvm_sin_reglas",
            "El diccionario no contiene reglas activas de módulos.",
        );
        return;
    }
    let deadline = state.deadline.min(Instant::now() + Duration::from_secs(6));
    let mut logs = 0;
    for instance in instances {
        if Instant::now() >= deadline || state.stop() {
            state.warn_once(
                None,
                "limite_jvm",
                "Se alcanzó el tiempo reservado para registros de carga.",
            );
            break;
        }
        if matches!(
            instance.correlation,
            Correlation::ProcessEnded
                | Correlation::ProcessUnconfirmed
                | Correlation::DirectoryUnavailable
        ) {
            continue;
        }
        let Some(folder) = &instance.game_dir else {
            continue;
        };
        let Some(name) = &instance.class_log else {
            state.warn(
                None,
                "jvm_sin_registro",
                format!(
                    "PID {} sin registro de carga configurado con el formato admitido.",
                    instance.pid
                ),
            );
            continue;
        };
        if logs >= MAX_LOGS {
            state.warn_once(
                None,
                "limite_jvm",
                "Se alcanzó el límite de registros de carga por análisis.",
            );
            break;
        }
        logs += 1;
        let directory = folder.join("logs");
        let path = directory.join(name.replace("%p", &instance.pid.to_string()));
        let file = paths::safe_directory(&directory).and_then(|()| paths::open_regular(&path));
        let (file, metadata) = match file.and_then(|file| Ok((file.metadata()?, file))) {
            Ok((metadata, file)) => (file, metadata),
            Err(error) => {
                state.warn(Some(&path), "registro_jvm_omitido", error.to_string());
                continue;
            }
        };
        let modified = metadata.modified().ok().map(DateTime::<Utc>::from);
        if modified.is_none_or(|time| time < instance.started_at) {
            state.warn(
                Some(&path),
                "registro_jvm_anterior",
                "Registro anterior a la instancia activa.",
            );
            continue;
        }
        let filename = path.file_name().unwrap_or_default().to_string_lossy();
        let item = Item {
            path: Some(&path),
            name: &filename,
            kind: Artifact::File,
            modified,
        };
        if let Err(error) = scan_reader(file, &item, instance, index, state, deadline) {
            state.warn(Some(&path), "registro_jvm_omitido", error.to_string());
        }
    }
    if logs == 0 {
        state.warn_once(None, "jvm_no_disponible", "No hay un registro de carga asociable a una instancia activa. El escaneo convencional sigue disponible.");
    }
}

fn scan_reader(
    reader: impl Read,
    item: &Item<'_>,
    instance: &Instance,
    index: &ModuleIndex,
    state: &mut ScanState<'_>,
    deadline: Instant,
) -> io::Result<()> {
    let mut reader = BufReader::new(reader.take(MAX_BYTES + 1));
    let mut bytes = Vec::with_capacity(MAX_LINE as usize + 1);
    let mut total = 0;
    let mut overlong = false;
    let mut seen = HashSet::new();
    let mut accepted = false;
    let mut complete = false;
    let now = Utc::now();
    for line in 1..=MAX_LINES {
        if line % 64 == 1 && (Instant::now() >= deadline || state.stop()) {
            break;
        }
        bytes.clear();
        let n = (&mut reader)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            complete = true;
            break;
        }
        total += n as u64;
        if total > MAX_BYTES {
            break;
        }
        let prior = overlong;
        overlong = !bytes.ends_with(b"\n");
        if prior || overlong {
            continue;
        }
        let Some((class, timestamp, source)) = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|line| event(line, instance.pid, instance.started_at, now))
        else {
            continue;
        };
        accepted = true;
        state.module_stats.runtime_classes += 1;
        let Some((id, anchored)) = modules::runtime_match(index, class) else {
            continue;
        };
        let root_class = class.split('$').next().unwrap_or(class);
        let origin = jar_basename(source).unwrap_or_default();
        if seen
            .iter()
            .any(|(name, jar, old_id)| name == root_class && jar == origin && *old_id == id)
        {
            continue;
        }
        if seen.len() >= MAX_RESULTS {
            break;
        }
        seen.insert((root_class.to_owned(), origin.to_owned(), id));
        let mut record = modules::module_evidence(
            index,
            id,
            modules::ModuleEvidenceKind::RuntimeClass,
            class.to_owned(),
            anchored,
        );
        record.instance_pid = Some(instance.pid);
        record.line = Some(line);
        record.log_time = Some(timestamp.to_rfc3339());
        if let Some(module) = &mut record.module {
            module.origin_jar = jar_basename(source).map(str::to_owned);
        }
        state.module_stats.reported += 1;
        state.record(item, record);
    }
    if !complete {
        state.warn(
            item.path,
            "limite_registro_jvm",
            "Lectura parcial por tiempo, volumen, número de líneas o resultados.",
        );
    } else if !accepted {
        state.warn(
            item.path,
            "registro_jvm_sin_sesion",
            "No se encontraron eventos con PID y hora compatibles con esta sesión.",
        );
    }
    Ok(())
}

fn event(
    line: &str,
    expected_pid: u32,
    start: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Option<(&str, DateTime<Utc>, &str)> {
    let mut rest = line;
    let mut next = || {
        let (part, after) = rest.strip_prefix('[')?.split_once(']')?;
        rest = after;
        Some(part.trim())
    };
    let utc = next()?;
    let uptime = next()?.strip_suffix("ms")?.parse::<i64>().ok()?;
    if next()?.parse::<u32>().ok()? != expected_pid || next()? != "info" || next()? != "class,load"
    {
        return None;
    }
    let time = DateTime::parse_from_str(utc, "%Y-%m-%dT%H:%M:%S%.f%z")
        .ok()?
        .to_utc();
    if !(0..=7 * 86_400_000).contains(&uptime) || time > now + chrono::Duration::seconds(2) {
        return None;
    }
    let offset = (time - start).num_milliseconds().checked_sub(uptime)?;
    if !(-2000..=15_000).contains(&offset) {
        return None;
    }
    let (class, source) = rest.trim().split_once(" source: ")?;
    if source.is_empty() || class.len() > 300 || !content::qualified_name(class) {
        return None;
    }
    Some((class, time, source))
}

fn jar_basename(source: &str) -> Option<&str> {
    let path = source
        .strip_prefix("file:/")
        .or_else(|| source.strip_prefix("jar:file:/"))?;
    let name = path.split('!').next()?.rsplit(['/', '\\']).next()?;
    (name.len() <= 160
        && name.to_ascii_lowercase().ends_with(".jar")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._%+ -".contains(&b)))
    .then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passive_reader_reports_deadline_and_preserves_io_errors() {
        use std::sync::atomic::AtomicBool;

        let cancel = AtomicBool::new(false);
        let mut state = ScanState::new(&cancel, Instant::now() + Duration::from_secs(5));
        let instance = Instance {
            pid: 42,
            started_at: Utc::now(),
            game_dir: None,
            launcher: None,
            launcher_source: None,
            profile_file: None,
            launch_version: None,
            game_version: None,
            loader: super::super::Loader::Unknown,
            loader_version: None,
            loader_version_source: None,
            startup_log: None,
            class_log: None,
            correlation: Correlation::StartupUnavailable,
            jcmd: None,
        };
        let item = Item {
            path: None,
            name: "example.log",
            kind: Artifact::File,
            modified: None,
        };
        let index = ModuleIndex::default();
        scan_reader(
            io::repeat(b' '),
            &item,
            &instance,
            &index,
            &mut state,
            Instant::now(),
        )
        .unwrap();
        assert!(
            state
                .warnings
                .iter()
                .any(|warning| warning.code == "limite_registro_jvm")
        );

        struct Inaccessible;
        impl Read for Inaccessible {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            }
        }
        let denied = scan_reader(
            Inaccessible,
            &item,
            &instance,
            &index,
            &mut state,
            Instant::now() + Duration::from_secs(1),
        )
        .unwrap_err();
        assert_eq!(denied.kind(), io::ErrorKind::PermissionDenied);
        assert!(state.findings.is_empty());
    }

    #[test]
    fn event_requires_same_pid_and_start_and_class_load_tags() {
        let start = DateTime::parse_from_rfc3339("2026-11-28T12:00:00.000Z")
            .unwrap()
            .to_utc();
        let now = start + chrono::Duration::seconds(6);
        let line = "[2026-11-28T12:00:01.200+0000][1000ms][42][info][class,load] demo.features.ExampleModule source: fixture";
        assert_eq!(
            event(line, 42, start, now).unwrap().0,
            "demo.features.ExampleModule"
        );
        assert!(event(line, 43, start, now).is_none());
        assert!(event(line, 42, start + chrono::Duration::minutes(1), now).is_none());
        assert!(event(&line.replace("class,load", "class,unload"), 42, start, now).is_none());
    }

    #[test]
    fn java_switch_requires_instance_relative_per_pid_log() {
        let opts =
            "-Xlog:class+load=info:file=logs/classes-%p.log:utctime,uptimemillis,pid,level,tags";
        assert_eq!(from_java_option(opts), Some("classes-%p.log"));
        assert!(from_java_option(&opts.replace("logs/", "logs/../")).is_none());
        assert!(from_java_option(&opts.replace("-%p", "")).is_none());
        assert!(from_java_option(&opts.replace("utctime,", "")).is_none());
    }
}
