use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use ezcatch_core::dictionary::Dictionary;
use ezcatch_core::dictionary_store::Store;
use ezcatch_core::scan::{self, Options, PROTOCOL, Profile};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Parser)]
#[command(version, about = "Motor local de EZCatch")]
struct Args {
    #[arg(long, global = true)]
    portable_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Dictionary,
    ValidateDictionary {
        file: PathBuf,
    },
    ImportDictionary {
        file: PathBuf,
    },
    UseDefaultDictionary,
    Scan {
        #[arg(long, value_enum, default_value_t = ScanProfile::Basic)]
        profile: ScanProfile,
        /// Language for the HTML report / idioma del informe HTML.
        #[arg(long, value_enum, default_value_t = ReportLanguage::Es)]
        language: ReportLanguage,
        #[arg(long)]
        root: Vec<PathBuf>,
        #[arg(long, requires = "root")]
        only_selected: bool,
        #[arg(long, conflicts_with = "only_selected")]
        active_instances: bool,
        #[arg(long, requires = "active_instances")]
        read_class_logs: bool,
        /// Consulta experimental de clases cargadas. Puede pausar temporalmente Minecraft.
        #[arg(long, requires = "active_instances")]
        inspect_jvm: bool,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        cancel_on_stdin: bool,
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=8))]
        threads: Option<u8>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ReportLanguage {
    Es,
    En,
}

#[derive(Clone, Copy, ValueEnum)]
enum ScanProfile {
    Basic,
    Moderate,
    Deep,
}

impl From<ScanProfile> for Profile {
    fn from(value: ScanProfile) -> Self {
        match value {
            ScanProfile::Basic => Self::Basic,
            ScanProfile::Moderate => Self::Moderate,
            ScanProfile::Deep => Self::Deep,
        }
    }
}

fn main() -> std::process::ExitCode {
    match execute(Args::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let _ = emit("error", json!({ "message": format!("{error:#}") }));
            std::process::ExitCode::FAILURE
        }
    }
}

fn execute(args: Args) -> Result<()> {
    if let Command::ValidateDictionary { file } = &args.command {
        let dictionary = Dictionary::read(file)?;
        dictionary.usable()?;
        return emit(
            "validated",
            json!({"version": dictionary.version.to_string(), "rules": dictionary.rules.len(), "module_rules": dictionary.modules.len(), "module_index_micros": dictionary.modules.index_micros}),
        );
    }
    let portable = match args.portable_dir {
        Some(path) => path,
        None => std::env::current_exe()?
            .parent()
            .context("motor sin directorio")?
            .to_owned(),
    };
    let persistent = match args.data_dir {
        Some(path) => path,
        None => PathBuf::from(
            std::env::var_os("LOCALAPPDATA").context("falta LOCALAPPDATA o --data-dir")?,
        )
        .join("EZCatch"),
    };
    let store = Store::new(portable, persistent);
    match args.command {
        Command::Dictionary => emit("dictionary", serde_json::to_value(store.status().0)?),
        Command::ImportDictionary { file } => {
            store.import(&file)?;
            emit("dictionary", serde_json::to_value(store.status().0)?)
        }
        Command::UseDefaultDictionary => {
            store.clear_import()?;
            emit("dictionary", serde_json::to_value(store.status().0)?)
        }
        Command::Scan {
            profile,
            language,
            root,
            only_selected,
            active_instances,
            read_class_logs,
            inspect_jvm,
            output,
            cancel_on_stdin,
            threads,
        } => {
            let cancel = Arc::new(AtomicBool::new(false));
            if cancel_on_stdin {
                let signal = Arc::clone(&cancel);
                std::thread::spawn(move || {
                    let mut stdin = io::stdin().lock();
                    let mut line = String::new();
                    if stdin.read_line(&mut line).is_ok() {
                        signal.store(true, Ordering::Relaxed);
                    }
                });
            }
            let (status, selection) = store.status();
            emit("dictionary", serde_json::to_value(&status)?)?;
            let Some(selection) = selection else {
                bail!(
                    "Falta un diccionario utilizable. Descarga dictionary.json desde GitHub e impórtalo o colócalo junto a EZCatch."
                );
            };
            let roots = root
                .into_iter()
                .map(std::path::absolute)
                .collect::<io::Result<Vec<_>>>()?;
            let options = Options {
                profile: profile.into(),
                roots,
                discover: !only_selected,
                active_instances,
                read_class_logs,
                inspect_jvm,
            };
            let mut result = scan::run_with_workers(
                selection,
                &options,
                &cancel,
                threads.map(usize::from),
                |progress| {
                    if emit(
                        "progress",
                        serde_json::to_value(progress).expect("progreso serializable"),
                    )
                    .is_err()
                    {
                        cancel.store(true, Ordering::Relaxed);
                    }
                },
            );
            let language = match language {
                ReportLanguage::Es => ezcatch_report::Language::Es,
                ReportLanguage::En => ezcatch_report::Language::En,
            };
            language.localize_evidence(&mut result);
            ezcatch_report::write_reports_in(&output, &result, language)?;
            emit(
                "finished",
                json!({
                    "findings": result.findings.len(), "workers": result.workers, "files": result.files,
                    "incomplete": result.incomplete, "cancelled": result.cancelled,
                    "warning_count": result.warning_count
                }),
            )
        }
        _ => unreachable!("los comandos de mantenimiento no requieren un almacén"),
    }
}

fn emit(kind: &str, data: Value) -> Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(
        &mut stdout,
        &json!({ "protocol": PROTOCOL, "type": kind, "data": data }),
    )?;
    writeln!(stdout)?;
    stdout.flush()?;
    Ok(())
}
