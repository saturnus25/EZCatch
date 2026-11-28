use super::{
    Item, ScanState,
    files::{FileJob, check_file},
};
use crate::dictionary::Dictionary;
use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::thread::available_parallelism;

const FILES_PER_BATCH: usize = 16;

pub(super) struct Workers {
    pool: Option<ThreadPool>,
    pending: Vec<FileJob>,
}

impl Workers {
    pub fn new(requested: Option<usize>) -> Self {
        let automatic = available_parallelism().map_or(1, |cores| cores.get().min(4));
        let count = requested.unwrap_or(automatic).clamp(1, 8);
        let pool = if count > 1 {
            ThreadPoolBuilder::new().num_threads(count).build().ok()
        } else {
            None
        };
        Self {
            pool,
            pending: Vec::with_capacity(FILES_PER_BATCH),
        }
    }

    pub fn count(&self) -> usize {
        self.pool
            .as_ref()
            .map_or(1, ThreadPool::current_num_threads)
    }

    pub fn push(
        &mut self,
        job: FileJob,
        dictionary: &Dictionary,
        state: &mut ScanState<'_>,
    ) -> bool {
        self.pending.push(job);
        if self.pending.len() < FILES_PER_BATCH {
            return false;
        }
        self.flush(dictionary, state);
        true
    }

    pub fn flush(&mut self, dictionary: &Dictionary, state: &mut ScanState<'_>) {
        if self.pending.is_empty() {
            return;
        }
        let cancel = state.cancel;
        let deadline = state.deadline;
        let inspect = |job: &FileJob| {
            let mut result = ScanState::new(cancel, deadline);
            if !result.stop() {
                result.files = 1;
                check_file(job, dictionary, &mut result);
            }
            result
        };
        if let Some(pool) = &self.pool {
            // Collect in traversal order so the configured caps, warnings, and evidence are stable.
            let results: Vec<_> = pool.install(|| self.pending.par_iter().map(inspect).collect());
            for result in results {
                merge(state, result);
            }
        } else {
            for job in &self.pending {
                merge(state, inspect(job));
            }
        }
        self.pending.clear();
    }
}

fn merge(state: &mut ScanState<'_>, result: ScanState<'_>) {
    state.files += result.files;
    state.module_stats.merge(result.module_stats);
    for (id, observed) in result.stats {
        let stat = state.stats.entry(id).or_default();
        stat.checks += observed.checks;
        stat.matches += observed.matches;
    }
    state.warning_count += result.warning_count.saturating_sub(result.warnings.len());
    for warning in result.warnings {
        if result.warning_codes.contains(warning.code) {
            state.warn_once(warning.path.as_deref(), warning.code, warning.message);
        } else {
            state.warn(warning.path.as_deref(), warning.code, warning.message);
        }
    }
    for finding in result.findings.into_values() {
        let physical_name = finding
            .path
            .as_deref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy());
        let item = Item {
            path: finding.path.as_deref(),
            name: physical_name.as_deref().unwrap_or(&finding.name),
            kind: finding.artifact,
            modified: finding.modified_at,
        };
        for evidence in finding.evidence {
            state.record(&item, evidence);
        }
    }
}
