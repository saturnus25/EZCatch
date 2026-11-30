use anyhow::{Context, Result, ensure};
use ezcatch_core::scan::ScanResult;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

mod html;
mod language;
pub use language::Language;

pub fn write_reports(destination: &Path, result: &ScanResult) -> Result<()> {
    write_reports_in(destination, result, Language::Es)
}

pub fn write_reports_in(destination: &Path, result: &ScanResult, language: Language) -> Result<()> {
    ensure!(!destination.exists(), "la carpeta de informe ya existe");
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = tempfile::Builder::new()
        .prefix(".ezcatch-report-")
        .tempdir_in(parent)
        .context("no se pudo crear el informe junto a la carpeta de destino")?;
    let mut json = BufWriter::new(File::create(temporary.path().join("informe.json"))?);
    serde_json::to_writer_pretty(&mut json, result)?;
    json.flush()?;
    drop(json);
    fs::write(
        temporary.path().join("informe.html"),
        html::render(result, language),
    )?;
    fs::rename(temporary.path(), destination)
        .context("no se pudo publicar la carpeta del informe")?;
    Ok(())
}
