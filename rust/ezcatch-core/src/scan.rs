mod classfile;
mod classlogs;
mod content;
mod files;
mod jcmd;
mod logs;
mod model;
mod modules;
mod parallel;
mod paths;
mod runtime;

pub use jcmd::Diagnostic as JcmdDiagnostic;
pub use model::{
    Artifact, Evidence, EvidenceStatus, Finding, Options, Profile, Progress, RuleStats, ScanResult,
    Warning,
};
pub use modules::{ModuleEvidence, ModuleEvidenceKind, ModuleStats};
pub use runtime::{Correlation, Instance, Loader};

use crate::dictionary::{Category, CompiledRule, Confidence};
use crate::dictionary_store::Selection;
use chrono::{DateTime, Utc};
use parallel::Workers;
use paths::{local_path, path_key};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub const PROTOCOL: u32 = 1;
const MAX_WARNINGS: usize = 100;
const MAX_FINDINGS: usize = 1000;
const MAX_EVIDENCE: usize = 24;

pub fn run(
    selection: Selection,
    options: &Options,
    cancel: &AtomicBool,
    progress: impl FnMut(Progress),
) -> ScanResult {
    run_with_workers(selection, options, cancel, None, progress)
}

pub fn run_with_workers(
    selection: Selection,
    options: &Options,
    cancel: &AtomicBool,
    workers: Option<usize>,
    mut progress: impl FnMut(Progress),
) -> ScanResult {
    let started_at = Utc::now();
    let limits = options.profile.limits();
    let mut workers = Workers::new(workers);
    let mut state = ScanState::new(cancel, Instant::now() + Duration::from_secs(limits.seconds));
    state.workers = workers.count();
    state.stats = selection
        .dictionary
        .rules
        .iter()
        .map(|rule| (rule.rule.id.clone(), RuleStats::default()))
        .collect();
    let rules = &selection.dictionary.rules;
    let mut roots = Vec::new();
    let runtime_checked = options.active_instances && !state.stop();
    let mut instances = if runtime_checked {
        progress(state.progress("Buscando instancias activas de Minecraft"));
        runtime::discover(&mut state)
    } else {
        Vec::new()
    };
    if runtime_checked {
        runtime::prepare(
            &mut instances,
            &mut roots,
            rules,
            options.profile,
            &mut state,
        );
    }
    if options.inspect_jvm && runtime_checked && !state.stop() {
        progress(state.progress("Consultando clases cargadas mediante jcmd"));
        jcmd::scan(&mut instances, &selection.dictionary.modules, &mut state);
    }
    progress(state.progress("Buscando carpetas de Minecraft"));
    let other_roots = paths::roots(options, &mut state);
    paths::merge_roots(&mut roots, other_roots, &mut state);
    if roots.is_empty() {
        state.warn(
            None,
            "sin_carpetas",
            "No se encontró ninguna carpeta de análisis.",
        );
    }
    if options.discover && !state.stop() {
        progress(state.progress("Enumerando procesos visibles"));
        scan_processes(rules, &mut state);
    }
    progress(state.progress("Revisando archivos y artefactos"));
    let mut visited = HashSet::new();
    for root in &roots {
        if state.stop() {
            break;
        }
        files::walk(
            root,
            options.profile,
            &selection.dictionary,
            &mut state,
            &mut visited,
            &mut workers,
            &mut progress,
        );
    }
    workers.flush(&selection.dictionary, &mut state);
    progress(state.progress("Preparando resultados"));
    runtime::finalize(&mut instances, &mut state);
    if options.read_class_logs && !state.stop() {
        progress(state.progress("Revisando registros de carga Java"));
        classlogs::scan(&instances, &selection.dictionary.modules, &mut state);
    }
    state.stop();
    if state.stats.values().all(|stat| stat.checks == 0)
        && state.module_stats.classes
            + state.module_stats.runtime_classes
            + state.module_stats.config_files
            == 0
    {
        state.warn(
            None,
            "sin_comprobaciones",
            "Ninguna regla activa pudo comprobarse en el alcance elegido.",
        );
    }
    let mut findings: Vec<_> = state.findings.into_values().collect();
    for finding in &mut findings {
        finding.evidence.sort_by(|left, right| {
            right
                .confidence
                .cmp(&left.confidence)
                .then(left.rule_id.cmp(&right.rule_id))
                .then(left.line.cmp(&right.line))
        });
    }
    findings.sort_by(|left, right| {
        right
            .confidence
            .cmp(&left.confidence)
            .then(right.modified_at.cmp(&left.modified_at))
            .then(left.path.cmp(&right.path))
            .then(left.name.cmp(&right.name))
    });
    for (index, finding) in findings.iter_mut().enumerate() {
        finding.id = format!("e{}", index + 1);
    }
    let cancelled = cancel.load(Ordering::Relaxed);
    ScanResult {
        schema_version: 1,
        app_version: env!("CARGO_PKG_VERSION"),
        profile: options.profile,
        started_at,
        finished_at: Utc::now(),
        dictionary: selection.info,
        roots: roots.into_iter().map(|root| root.path).collect(),
        detected_locations: options.discover,
        workers: state.workers,
        entries: state.entries,
        files: state.files,
        processes: state.processes,
        runtime_checked,
        effective_load_verification: match (options.inspect_jvm, options.read_class_logs) {
            (true, true) => "jcmd_and_class_events",
            (true, false) => "jcmd_snapshot",
            (false, true) => "class_events_only",
            (false, false) => "not_requested",
        },
        jcmd_requested: options.inspect_jvm,
        class_logs_requested: options.read_class_logs,
        instances,
        cancelled,
        incomplete: cancelled || state.warning_count != 0,
        warning_count: state.warning_count,
        warnings: state.warnings,
        rule_stats: state.stats,
        module_stats: state.module_stats,
        findings,
    }
}

struct ScanState<'a> {
    cancel: &'a AtomicBool,
    deadline: Instant,
    workers: usize,
    entries: usize,
    files: usize,
    processes: usize,
    runtime_inventory_complete: bool,
    reviewed_startup_logs: HashSet<String>,
    warnings: Vec<Warning>,
    warning_codes: HashSet<&'static str>,
    warning_count: usize,
    findings: HashMap<String, Finding>,
    stats: BTreeMap<String, RuleStats>,
    module_stats: ModuleStats,
}

impl<'a> ScanState<'a> {
    fn new(cancel: &'a AtomicBool, deadline: Instant) -> Self {
        Self {
            cancel,
            deadline,
            workers: 1,
            entries: 0,
            files: 0,
            processes: 0,
            runtime_inventory_complete: true,
            reviewed_startup_logs: HashSet::new(),
            warnings: Vec::new(),
            warning_codes: HashSet::new(),
            warning_count: 0,
            findings: HashMap::new(),
            stats: BTreeMap::new(),
            module_stats: ModuleStats::default(),
        }
    }

    fn stats_for(&mut self, rule: &CompiledRule) -> &mut RuleStats {
        if !self.stats.contains_key(&rule.rule.id) {
            self.stats
                .insert(rule.rule.id.clone(), RuleStats::default());
        }
        self.stats
            .get_mut(&rule.rule.id)
            .expect("estadísticas de la regla")
    }

    fn warn(&mut self, path: Option<&Path>, code: &'static str, message: impl Into<String>) {
        self.warning_count += 1;
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(Warning {
                path: path.map(Path::to_owned),
                code,
                message: message.into(),
            });
        }
    }

    fn warn_once(&mut self, path: Option<&Path>, code: &'static str, message: impl Into<String>) {
        if self.warning_codes.insert(code) {
            self.warn(path, code, message);
        }
    }

    fn stop(&mut self) -> bool {
        if Instant::now() >= self.deadline {
            self.warn_once(
                None,
                "limite_tiempo",
                "Se alcanzó el límite de tiempo del perfil.",
            );
            return true;
        }
        self.cancel.load(Ordering::Relaxed)
    }

    fn progress(&self, phase: &'static str) -> Progress {
        Progress {
            phase,
            workers: self.workers,
            entries: self.entries,
            files: self.files,
            findings: self.findings.len(),
        }
    }

    fn matches(&mut self, rule: &CompiledRule, candidate: &str) -> bool {
        let stat = self.stats_for(rule);
        stat.checks += 1;
        if !rule.matches(candidate) {
            return false;
        }
        stat.matches += 1;
        true
    }

    fn record(&mut self, item: &Item<'_>, evidence: Evidence) {
        let mut key = item.path.map_or_else(
            || format!("process:{}", item.name.to_ascii_lowercase()),
            path_key,
        );
        if matches!(
            evidence.status,
            EvidenceStatus::VerifiedLoaded | EvidenceStatus::JvmSnapshot
        ) {
            use std::fmt::Write;
            write!(
                key,
                "\0class:{:?}:{}",
                evidence.instance_pid, evidence.observed
            )
            .expect("String escribible");
        }
        if let Some(member) = &evidence.archive_member {
            use std::fmt::Write;
            write!(key, "\u{0}{member}").expect("se puede escribir en String");
        }
        if !self.findings.contains_key(&key) && self.findings.len() >= MAX_FINDINGS {
            self.warn_once(
                None,
                "limite_hallazgos",
                "Se alcanzó el máximo de hallazgos del informe.",
            );
            return;
        }
        let finding = self.findings.entry(key).or_insert_with(|| Finding {
            id: String::new(),
            path: item.path.map(Path::to_owned),
            name: evidence.archive_member.as_ref().map_or_else(
                || item.name.to_owned(),
                |member| format!("{}!/{member}", item.name),
            ),
            artifact: item.kind,
            confidence: Confidence::Low,
            modified_at: item.modified,
            evidence: Vec::new(),
            instance_pids: Vec::new(),
        });
        if let Some(prior) = finding.evidence.iter_mut().find(|prior| {
            prior.rule_id == evidence.rule_id
                && prior.observed == evidence.observed
                && prior.line == evidence.line
        }) {
            if evidence.status == EvidenceStatus::ActiveStartup {
                *prior = evidence;
            }
            return;
        }
        if finding.evidence.len() >= MAX_EVIDENCE {
            self.warn_once(
                None,
                "limite_evidencias",
                "Se limitó el número de evidencias por artefacto.",
            );
            return;
        }
        finding.evidence.push(evidence);
        finding.confidence = finding
            .evidence
            .iter()
            .map(|record| record.confidence)
            .max()
            .unwrap_or_default();
    }
}

struct Item<'a> {
    path: Option<&'a Path>,
    name: &'a str,
    kind: Artifact,
    modified: Option<DateTime<Utc>>,
}

fn scan_processes(rules: &[CompiledRule], state: &mut ScanState) {
    let mut system = System::new();
    let process_rules: Vec<_> = rules
        .iter()
        .filter(|rule| rule.rule.category == Category::Process)
        .collect();
    let mut refresh = ProcessRefreshKind::nothing();
    if !process_rules.is_empty() {
        refresh = refresh.with_exe(UpdateKind::OnlyIfNotSet);
    }
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);
    state.processes = system.processes().len();
    if process_rules.is_empty() {
        return;
    }
    for process in system.processes().values() {
        if state.stop() {
            break;
        }
        let name = process.name().to_string_lossy();
        let local_exe = process.exe().filter(|path| local_path(path));
        let item = Item {
            path: local_exe,
            name: &name,
            kind: Artifact::Process,
            modified: None,
        };
        for rule in &process_rules {
            if state.matches(rule, &name) {
                state.record(&item, model::from_rule(rule, name.to_string(), None, None));
            }
        }
    }
}
