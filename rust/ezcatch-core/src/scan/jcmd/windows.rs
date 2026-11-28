mod installations;
mod process;

use super::Diagnostic;
use super::protocol::{self, Query};
use crate::dictionary::ModuleIndex;
use crate::scan::{Artifact, Instance, Item, ScanState, modules};
use installations::{Catalog, Java, Tool};
use process::{Failure, Target, budget};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const MAX_INSTANCES: usize = 4;
const MAX_DURATION: Duration = Duration::from_secs(22);
const MAX_CLASSES_OUTPUT: usize = 16 * 1024 * 1024;
const MAX_HELP_OUTPUT: usize = 64 * 1024;
const MAX_CLASSES: usize = 200_000;
const MAX_MATCHES: usize = 48;

pub(super) fn scan(instances: &mut [Instance], index: &ModuleIndex, state: &mut ScanState<'_>) {
    let deadline = state.deadline.min(Instant::now() + MAX_DURATION);
    let mut catalog = Catalog::default();
    let mut stop_after_timeout = false;
    for (ordinal, instance) in instances.iter_mut().enumerate() {
        let start = Instant::now();
        let mut diagnostic = Diagnostic::default();
        let outcome = if stop_after_timeout {
            Err(Failure::new(
                "skipped_after_timeout",
                "Consulta omitida tras un jcmd agotado en otra instancia.",
            ))
        } else if ordinal >= MAX_INSTANCES {
            Err(Failure::new(
                "instance_limit",
                "Se alcanzó el límite de cuatro instancias por análisis.",
            ))
        } else {
            inspect(
                instance,
                index,
                state,
                deadline,
                &mut catalog,
                &mut diagnostic,
            )
        };
        diagnostic.duration_ms = start.elapsed().as_millis() as u64;
        match outcome {
            Ok(()) if diagnostic.status != "partial" => {
                diagnostic.status = "ok";
                diagnostic.message = "Inventario de clases recibido de la JVM.".into();
                if index.is_empty() {
                    diagnostic
                        .message
                        .push_str(" El diccionario local no contiene reglas genéricas activas.");
                }
            }
            Ok(()) => {}
            Err(error) => {
                stop_after_timeout |= error.code == "timeout";
                diagnostic.status = error.code;
                diagnostic.message = error.detail;
            }
        }
        if diagnostic.status != "ok" || index.is_empty() {
            state.warn(
                None,
                "jcmd_inspeccion",
                format!("jcmd · PID {} · {}", instance.pid, diagnostic.message),
            );
        }
        instance.jcmd = Some(diagnostic);
    }
}

fn inspect(
    instance: &Instance,
    index: &ModuleIndex,
    state: &mut ScanState<'_>,
    deadline: Instant,
    catalog: &mut Catalog,
    diagnostic: &mut Diagnostic,
) -> Result<(), Failure> {
    budget(deadline, state.cancel)?;
    let process = Target::open(instance)?;
    let executable = process.image_path()?;
    let java = Java::from_executable(&executable).ok_or_else(|| {
        Failure::new(
            "java_version_unknown",
            "No se pudo identificar la versión y arquitectura de Java en el ejecutable activo.",
        )
    })?;
    diagnostic.java_version = Some(java.version.clone());
    let tool = catalog
        .find(&executable, &java, deadline)
        .map_err(|details| Failure::new("tool_unavailable", details))?;
    diagnostic.jcmd_version = Some(tool.java.version.clone());
    diagnostic.command = Some("help");
    let help = process.query(tool, &["help"], MAX_HELP_OUTPUT, deadline, state.cancel)?;
    let commands: Vec<_> = Query::ORDER
        .into_iter()
        .filter(|&query| protocol::available(&help, query))
        .collect();
    if commands.is_empty() {
        return Err(Failure::new(
            "commands_unavailable",
            "La JVM respondió a help y carece de VM.classes, VM.class_hierarchy y VM.classloaders.",
        ));
    }
    if help.lines().any(|line| line.trim() == "VM.version") {
        diagnostic.command = Some("VM.version");
        match process.query(
            tool,
            &["VM.version"],
            MAX_HELP_OUTPUT,
            deadline,
            state.cancel,
        ) {
            Ok(version) => {
                if let Some(version) = version
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("JDK "))
                    && let Some(major) = installations::major(version)
                {
                    diagnostic.java_version = Some(version.to_owned());
                    if major != java.major {
                        return Err(Failure::new(
                            "version_mismatch",
                            "La versión declarada por la JVM difiere de la versión del jcmd compatible identificado.",
                        ));
                    }
                }
            }
            Err(err) if err.code == "command_rejected" || err.code == "response_format" => {}
            Err(err) => return Err(err),
        }
    }

    let mut rejected = Vec::new();
    for query in commands {
        let command = query.command();
        diagnostic.command = Some(command);
        let args: &[&str] = if query == Query::Loaders {
            &[command, "show-classes=true", "fold=false"]
        } else {
            &[command]
        };
        let output = match process.query(tool, args, MAX_CLASSES_OUTPUT, deadline, state.cancel) {
            Ok(output) => output,
            Err(err) if err.code == "command_rejected" || err.code == "response_format" => {
                rejected.push(format!("{command}: {}", err.detail));
                continue;
            }
            Err(err) => return Err(err),
        };
        let Some(classes) = protocol::classes(&output, query) else {
            rejected.push(format!("{command}: formato de listado no reconocido."));
            continue;
        };
        let (examined, matches, partial) = match_classes(classes, index, deadline, state.cancel)?;
        if examined == 0 {
            rejected.push(format!(
                "{command}: no devolvió filas de clases reconocibles."
            ));
            continue;
        }
        diagnostic.classes_examined = examined;
        diagnostic.module_matches = matches.len();
        if partial {
            diagnostic.status = "partial";
            diagnostic.message =
                "Se limitó el número de clases o coincidencias del inventario.".into();
        }
        state.module_stats.runtime_classes += examined;
        for (class, id, anchored) in matches {
            let item = Item {
                path: None,
                name: class,
                kind: Artifact::Process,
                modified: None,
            };
            let mut record = modules::module_evidence(
                index,
                id,
                modules::ModuleEvidenceKind::JcmdClass,
                class.to_owned(),
                anchored,
            );
            record.instance_pid = Some(instance.pid);
            state.module_stats.reported += 1;
            state.record(&item, record);
        }
        return Ok(());
    }

    Err(Failure::new("command_rejected", rejected.join(" ")))
}

type Match<'a> = (&'a str, usize, bool);

fn match_classes<'a>(
    classes: impl Iterator<Item = &'a str>,
    index: &ModuleIndex,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<(usize, Vec<Match<'a>>, bool), Failure> {
    let mut examined = 0;
    let mut matches = Vec::new();
    let mut seen = HashSet::new();
    let mut partial = false;
    for class in classes {
        if examined % 256 == 0 {
            budget(deadline, cancel)?;
        }
        if examined == MAX_CLASSES {
            partial = true;
            break;
        }
        examined += 1;
        if let Some((id, anchored)) = modules::runtime_match(index, class) {
            let root = class.split('$').next().unwrap_or(class);
            if seen.contains(&(root, id)) {
                continue;
            }
            if matches.len() == MAX_MATCHES {
                partial = true;
                continue;
            }
            seen.insert((root, id));
            matches.push((class, id, anchored));
        }
    }
    budget(deadline, cancel)?;
    Ok((examined, matches, partial))
}
