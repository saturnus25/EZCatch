use super::{EvidenceStatus, Item, ScanState, model, runtime};
use crate::dictionary::{CompiledRule, LogContext, PatternType};
use flate2::read::MultiGzDecoder;
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    sync::LazyLock,
    time::{Duration, SystemTime},
};

const MAX_LOG: u64 = 4 * 1024 * 1024;
pub(super) const MAX_LOG_LINE: u64 = 8192;
const LOG_DAYS: u64 = 30;
const STARTUP_LIMITATION: &str = "El cargador incluyó el mod en la lista de arranque de la instancia. Esto no verifica la carga efectiva ni el uso.";

static MOD_LIST_HEADER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^\[\d{2}:\d{2}:\d{2}\] \[(?:main|Render thread)/INFO\]: (?:\[(?:Fabric|Quilt)Loader(?:/[^]]+)?\] )?Loading [1-9][0-9]{0,3} mods?:$").expect("formato fijo de Fabric Loader")
});
static FABRIC_LINE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^\t[- |\\]{1,30} [a-z0-9_-]{2,128} [A-Za-z0-9][A-Za-z0-9+.~_-]{0,95}$")
        .expect("formato fijo de lista Fabric")
});

pub(super) fn relevant_log(name: &str, meta: &fs::Metadata) -> bool {
    let name = name.to_ascii_lowercase();
    name == "latest.log"
        || ((name.ends_with(".log")
            || name.ends_with(".log.gz")
            || name.starts_with("crash-") && name.ends_with(".txt"))
            && meta
                .modified()
                .ok()
                .and_then(|date| SystemTime::now().duration_since(date).ok())
                .is_none_or(|age| age <= Duration::from_secs(LOG_DAYS * 86_400)))
}

pub(super) fn read_log(
    item: &Item<'_>,
    size: u64,
    rules: &[&CompiledRule],
    state: &mut ScanState<'_>,
    file: fs::File,
    active: Option<runtime::ActiveLog>,
) {
    let path = item.path.expect("un registro tiene ruta");
    if size > MAX_LOG {
        state.warn(
            Some(path),
            "log_omitido",
            "Registro por encima del límite de 4 MiB.",
        );
        return;
    }
    let reader: Box<dyn Read> = if item.name.to_ascii_lowercase().ends_with(".gz") {
        Box::new(MultiGzDecoder::new(file.take(MAX_LOG + 1)))
    } else {
        Box::new(file)
    };
    let mut reader = BufReader::new(reader.take(MAX_LOG + 1));
    let mut buffer = Vec::new();
    let mut line = 0;
    let mut total = 0;
    let mut continuation = false;
    let mut list = None;
    let mut quilt_columns = None;
    let mut active_list_consumed = false;
    while !state.stop() {
        buffer.clear();
        match (&mut reader)
            .take(MAX_LOG_LINE + 1)
            .read_until(b'\n', &mut buffer)
        {
            Ok(0) => break,
            Ok(count) => total += count as u64,
            Err(error) => {
                state.warn(Some(path), "log_omitido", error.to_string());
                break;
            }
        }
        if total > MAX_LOG {
            state.warn(
                Some(path),
                "limite_log",
                "Se alcanzó el límite de 4 MiB de texto.",
            );
            break;
        }
        if continuation {
            continuation = !buffer.ends_with(b"\n");
            continue;
        }
        line += 1;
        if buffer.len() as u64 > MAX_LOG_LINE {
            continuation = !buffer.ends_with(b"\n");
            list = None;
            state.warn_once(
                Some(path),
                "linea_larga",
                "Se omitieron líneas de registro de más de 8192 bytes.",
            );
            continue;
        }
        let Ok(text) = std::str::from_utf8(&buffer) else {
            list = None;
            state.warn_once(
                Some(path),
                "log_codificacion",
                "Se omitieron líneas de registro con codificación inválida.",
            );
            continue;
        };
        let text = text.trim_end_matches(['\r', '\n']);
        let mut marker = None;
        if MOD_LIST_HEADER.is_match(text) {
            let session = active.as_ref().filter(|session| {
                !active_list_consumed
                    && line > session.startup_line
                    && line <= session.startup_line + 32
                    && session.matches_time(text)
                    && (!text.contains("[FabricLoader")
                        || session.loader == runtime::Loader::Fabric)
                    && (!text.contains("[QuiltLoader") || session.loader == runtime::Loader::Quilt)
            });
            active_list_consumed |= session.is_some();
            list = log_time(text).map(|time| (time, 0usize, session));
            quilt_columns = None;
        } else if let Some((_, count, _)) = &mut list {
            *count += 1;
            if *count == 1 {
                quilt_columns = quilt_header(text);
            }
            let table_format_line =
                quilt_columns.is_some() && (*count == 1 || quilt_separator(text));
            if *count <= 1024 && !table_format_line {
                if quilt_columns.is_none() && FABRIC_LINE.is_match(text) {
                    let id = text
                        .trim_start_matches(['\t', ' ', '-', '|', '\\'])
                        .split_ascii_whitespace()
                        .next()
                        .unwrap_or_default();
                    marker = Some((LogContext::FabricModList, id));
                } else if let Some(columns) = quilt_columns {
                    marker = quilt_row(text, columns).map(|id| (LogContext::QuiltModList, id));
                }
            }
            if *count > 1024 || marker.is_none() && !table_format_line {
                list = None;
            }
        }
        for rule in rules {
            let subject = match rule.rule.log_context {
                Some(context) => marker
                    .filter(|(kind, _)| *kind == context)
                    .map(|(_, id)| match (context, rule.rule.pattern_type) {
                        (LogContext::FabricModList, PatternType::Exact | PatternType::Regex) => {
                            text
                        }
                        _ => id,
                    }),
                None => Some(text),
            };
            if subject.is_some_and(|value| state.matches(rule, value)) {
                let contextual = marker.filter(|(kind, _)| Some(*kind) == rule.rule.log_context);
                let mut record = model::from_rule(
                    rule,
                    contextual.map_or_else(
                        || "Marcador contextual coincidente".to_owned(),
                        |(_, id)| id.to_owned(),
                    ),
                    Some(line),
                    log_time(text).or_else(|| list.as_ref().map(|(time, _, _)| time.clone())),
                );
                if let Some((kind, _)) = contextual
                    && let Some(session) = list.as_ref().and_then(|(_, _, session)| *session)
                    && matches!(
                        (kind, session.loader),
                        (LogContext::FabricModList, runtime::Loader::Fabric)
                            | (LogContext::QuiltModList, runtime::Loader::Quilt)
                    )
                {
                    record.status = EvidenceStatus::ActiveStartup;
                    record.instance_pid = Some(session.pid);
                    record.limitation = STARTUP_LIMITATION;
                }
                state.record(item, record);
            }
        }
    }
}

fn quilt_header(text: &str) -> Option<usize> {
    let cells = text.strip_prefix('|')?.strip_suffix('|')?;
    let mut columns = cells.split('|').map(str::trim);
    let prefix: Vec<_> = columns.by_ref().take(5).collect();
    (prefix == ["Index", "Mod", "ID", "Version", "Type"]
        && columns.next() == Some("File Hash (SHA-1)")
        && columns.next() == Some("File(s)"))
    .then(|| 7 + usize::from(columns.next() == Some("Sub-File")))
}

fn quilt_separator(text: &str) -> bool {
    text.starts_with('|')
        && text.ends_with('|')
        && text.bytes().all(|b| matches!(b, b'|' | b'-' | b':'))
}

fn quilt_row(text: &str, columns: usize) -> Option<&str> {
    let mut cells = text
        .strip_prefix('|')?
        .strip_suffix('|')?
        .split('|')
        .map(str::trim);
    let index = cells.next()?;
    let _name = cells.next()?;
    let id = cells.next()?;
    let version = cells.next()?;
    let kind = cells.next()?;
    (cells.count() + 5 == columns
        && index.parse::<u16>().is_ok()
        && (2..=128).contains(&id.len())
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(&byte)
        })
        && !version.is_empty()
        && version.len() <= 96
        && !kind.is_empty())
    .then_some(id)
}

pub(super) fn log_time(text: &str) -> Option<String> {
    let value = text.strip_prefix('[')?.get(..8)?;
    chrono::NaiveTime::parse_from_str(value, "%H:%M:%S").ok()?;
    (text.as_bytes().get(9) == Some(&b']')).then(|| value.to_owned())
}
