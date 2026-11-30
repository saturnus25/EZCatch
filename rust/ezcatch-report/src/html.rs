use super::Language;
use base64::{Engine, engine::general_purpose::STANDARD};
use ezcatch_core::dictionary::Category;
use ezcatch_core::scan::{EvidenceStatus, ScanResult};
use sha2::{Digest, Sha256};
use std::fmt::Write;

const CSS: &str = include_str!("report.css");
const JS: &str = include_str!("report.js");

// Both formats are literals so Rust checks their arguments at compile time.
macro_rules! write_localized {
    ($language:expr, $output:expr, $es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $language {
            Language::Es => write!($output, $es $(, $arg)*),
            Language::En => write!($output, $en $(, $arg)*),
        }
    };
}

pub fn render(result: &ScanResult, language: Language) -> String {
    let mut html = String::new();
    let script = JS.replace("\r\n", "\n").replace('\r', "\n");
    let csp_hash = STANDARD.encode(Sha256::digest(script.as_bytes()));
    write_localized!(language, html, r#"<!doctype html>
<html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-{csp_hash}'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>Informe EZCatch</title><style>{CSS}</style></head>
<body><main><header><p class="brand">EZCatch</p><h1>Informe de revisión</h1>
<p>Los hallazgos identifican artefactos o rastros. Su presencia no demuestra el uso de trampas. Revisa cada evidencia en su contexto.</p></header>"#, r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-{csp_hash}'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>EZCatch report</title><style>{CSS}</style></head>
<body><main><header><p class="brand">EZCatch</p><h1>Scan report</h1>
<p>Findings identify artifacts or traces. Establishing whether cheats were used requires additional evidence. Review each finding in context.</p></header>"#).unwrap();
    let status = if result.cancelled {
        language.text(
            "Cancelado · resultados parciales",
            "Cancelled · partial results",
        )
    } else if result.incomplete {
        language.text(
            "Incompleto · revisa los avisos",
            "Incomplete · review the warnings",
        )
    } else {
        language.text("Análisis finalizado", "Scan finished")
    };
    write_localized!(language, html, r#"<section class="summary" aria-label="Resumen">
<dl><div><dt>Perfil</dt><dd>{}</dd></div><div><dt>Archivos revisados</dt><dd>{}</dd></div>
<div><dt>Hallazgos</dt><dd>{}</dd></div><div><dt>Estado</dt><dd>{}</dd></div></dl>
<p>Finalizado <time datetime="{}">{}</time> · Escáner {} · Diccionario {} ({}, publicado el {}, {} reglas)</p>
<p class="path">Origen del diccionario: {}</p></section>"#, r#"<section class="summary" aria-label="Summary">
<dl><div><dt>Profile</dt><dd>{}</dd></div><div><dt>Files scanned</dt><dd>{}</dd></div>
<div><dt>Findings</dt><dd>{}</dd></div><div><dt>Status</dt><dd>{}</dd></div></dl>
<p>Finished <time datetime="{}">{}</time> · Scanner {} · Dictionary {} ({}, published {}, {} rules)</p>
<p class="path">Dictionary source: {}</p></section>"#,
        language.engine_label(result.profile.label()), result.files, result.findings.len(), status,
        result.finished_at.to_rfc3339(), result.finished_at.format(language.text("%d/%m/%Y %H:%M UTC", "%Y-%m-%d %H:%M UTC")), result.app_version,
        escape(&result.dictionary.version), language.engine_label(result.dictionary.origin), result.dictionary.published_at.format(language.text("%d/%m/%Y", "%Y-%m-%d")),
        result.dictionary.rules, escape(&result.dictionary.source)).unwrap();
    render_instances(&mut html, result, language);
    html.push_str(language.text(r#"<section aria-labelledby="title-findings"><h2 id="title-findings">Hallazgos</h2>
<div id="filters" class="filters" hidden>
<label>Buscar en ruta o evidencia <input id="query" type="search" autocomplete="off"></label>
<label>Confianza <select id="confidence"><option value="">Todas</option><option>Confirmada</option><option>Alta</option><option>Media</option><option>Baja</option></select></label>
<label>Tipo <select id="category"><option value="">Todos</option>"#, r#"<section aria-labelledby="title-findings"><h2 id="title-findings">Findings</h2>
<div id="filters" class="filters" hidden>
<label>Search paths or evidence <input id="query" type="search" autocomplete="off"></label>
<label>Confidence <select id="confidence"><option value="">All</option><option>Confirmed</option><option>High</option><option>Medium</option><option>Low</option></select></label>
<label>Type <select id="category"><option value="">All</option>"#));
    for category in [
        Category::Filename,
        Category::Path,
        Category::Sha256,
        Category::JarMetadata,
        Category::JarContent,
        Category::LogPattern,
        Category::Process,
        Category::Module,
    ] {
        write!(
            html,
            "<option>{}</option>",
            category_label(category, language)
        )
        .unwrap();
    }
    html.push_str(language.text(r#"<option>Cliente conocido</option><option>Clase JVM</option><option>Rastro histórico</option></select></label></div><p id="status" role="status"></p>"#, r#"<option>Known client</option><option>JVM class</option><option>Historical trace</option></select></label></div><p id="status" role="status"></p>"#));
    if result.findings.is_empty() {
        html.push_str(language.text("<p>No hubo coincidencias en el alcance revisado. Consulta la cobertura y los avisos.</p>", "<p>No matches were found in the scanned scope. Review coverage and warnings.</p>"));
    } else {
        html.push_str(language.text(r#"<div class="table-wrap" tabindex="0" role="region" aria-labelledby="evidence-caption">
<table id="evidence"><caption id="evidence-caption">Artefactos y evidencias</caption>
<thead><tr><th scope="col" data-type="number" aria-sort="descending">Confianza</th>
<th scope="col" data-type="text">Artefacto y ruta</th><th scope="col">Evidencias</th></tr></thead><tbody>"#, r#"<div class="table-wrap" tabindex="0" role="region" aria-labelledby="evidence-caption">
<table id="evidence"><caption id="evidence-caption">Artifacts and evidence</caption>
<thead><tr><th scope="col" data-type="number" aria-sort="descending">Confidence</th>
<th scope="col" data-type="text">Artifact and path</th><th scope="col">Evidence</th></tr></thead><tbody>"#));
        for finding in &result.findings {
            let mut categories = finding
                .evidence
                .iter()
                .map(|row| category_label(row.category, language))
                .collect::<Vec<_>>();
            if finding.evidence.iter().any(|row| !row.family.is_empty()) {
                categories.push(language.text("Cliente conocido", "Known client"));
            }
            if finding.evidence.iter().any(|row| {
                matches!(
                    row.status,
                    EvidenceStatus::VerifiedLoaded | EvidenceStatus::JvmSnapshot
                )
            }) {
                categories.push(language.text("Clase JVM", "JVM class"));
            }
            if finding
                .evidence
                .iter()
                .any(|row| row.status == EvidenceStatus::Historical)
            {
                categories.push(language.text("Rastro histórico", "Historical trace"));
            }
            categories.sort_unstable();
            categories.dedup();
            write!(html, r#"<tr data-confidence="{}" data-categories="{}"><td data-value="{}"><span class="level">{}</span></td>
<th scope="row" data-value="{}"><span class="artifact">{}</span>"#,
                language.engine_label(finding.confidence.label()), categories.join("|"), finding.confidence as u8, language.engine_label(finding.confidence.label()),
                escape(&finding.path.as_ref().map(|path| path.display().to_string()).unwrap_or_else(|| finding.name.clone())),
                escape(&finding.name)).unwrap();
            if let Some(path) = &finding.path {
                write_localized!(language, html, r#"<code class="path" id="p-{}" dir="ltr">{}</code>
<div class="actions" hidden><button type="button" command="--copy" commandfor="p-{}">Copiar ruta</button>
<button type="button" data-open="{}" hidden>Abrir ubicación</button></div>"#, r#"<code class="path" id="p-{}" dir="ltr">{}</code>
<div class="actions" hidden><button type="button" command="--copy" commandfor="p-{}">Copy path</button>
<button type="button" data-open="{}" hidden>Open location</button></div>"#,
                    finding.id, escape(&path.display().to_string()), finding.id, finding.id).unwrap();
            }
            if !finding.instance_pids.is_empty() {
                write_localized!(
                    language,
                    html,
                    "<small>Carpeta de instancia · PID {}</small>",
                    "<small>Instance folder · PID {}</small>",
                    finding
                        .instance_pids
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
                .unwrap();
            }
            if let Some(modified) = finding.modified_at {
                write_localized!(
                    language,
                    html,
                    "<small>Modificado {}</small>",
                    "<small>Modified {}</small>",
                    modified.format(language.text("%d/%m/%Y %H:%M UTC", "%Y-%m-%d %H:%M UTC"))
                )
                .unwrap();
            }
            html.push_str("</th><td><ul class=\"evidence\">");
            for record in &finding.evidence {
                write_localized!(language, html, r#"<li><strong>{}</strong> · {} · {}<br><b>{}</b><br>{}<br><code>{}</code><br><small>{} · {}
<br>Regla <code>{}</code> · Fuente <code>{}</code></small>"#, r#"<li><strong>{}</strong> · {} · {}<br><b>{}</b><br>{}<br><code>{}</code><br><small>{} · {}
<br>Rule <code>{}</code> · Source <code>{}</code></small>"#,
                    escape(record.module.as_ref().map_or(record.family.as_str(), |module| module.name.as_str())),
                    category_label(record.category, language),
                    language.engine_label(record.confidence.label()),
                    if record.module.is_some() && record.status == EvidenceStatus::Disk { language.text("Indicio de módulo en disco", "Module trace on disk") } else { language.engine_label(record.status.label()) },
                    escape(&record.description),
                    escape(&record.observed),
                    escape(&language.criterion(&record.criterion)),
                    escape(language.engine_label(record.limitation)),
                    escape(&record.rule_id),
                    escape(&record.source_url)
                )
                .unwrap();
                if let Some(module) = &record.module {
                    write_localized!(language, html, "<br><small>Categorías {}. Clases de módulos distintas en el mismo JAR: {}.</small>", "<br><small>Categories: {}. Distinct module classes in the same JAR: {}.</small>",
                        escape(&module.categories.iter().map(|tag| category_tag(tag, language)).collect::<Vec<_>>().join(" · ")),
                        module.structural_modules).unwrap();
                }
                if let Some(origin) = record
                    .module
                    .as_ref()
                    .and_then(|module| module.origin_jar.as_deref())
                {
                    write_localized!(
                        language,
                        html,
                        "<br><small>Origen declarado por Java <code>{}</code></small>",
                        "<br><small>Source reported by Java <code>{}</code></small>",
                        escape(origin)
                    )
                    .unwrap();
                }
                if let Some(pid) = record.instance_pid {
                    write!(html, "<br><small>PID {pid}</small>").unwrap();
                }
                if let Some(entry) = &record.jar_entry {
                    write!(
                        html,
                        "<br><small>{} <code>{}</code></small>",
                        record
                            .jar_field
                            .map(|field| language.engine_label(field.label()))
                            .unwrap_or("Descriptor"),
                        escape(entry)
                    )
                    .unwrap();
                }
                if let Some(line) = record.line {
                    write_localized!(
                        language,
                        html,
                        "<br><small>Línea {line}",
                        "<br><small>Line {line}"
                    )
                    .unwrap();
                    if let Some(time) = &record.log_time {
                        write_localized!(
                            language,
                            html,
                            " · hora del registro {}",
                            " · log time {}",
                            escape(time)
                        )
                        .unwrap();
                    }
                    html.push_str("</small>");
                }
                html.push_str("</li>");
            }
            html.push_str("</ul></td></tr>");
        }
        html.push_str("</tbody></table></div>");
    }
    html.push_str(language.text(
        "</section><section><h2>Alcance y cobertura</h2>",
        "</section><section><h2>Scope and coverage</h2>",
    ));
    write_localized!(language, html, "<p>Se enumeraron {} entradas y {} procesos visibles. Se registraron {} avisos. Se muestran hasta 100 avisos.</p>", "<p>Enumerated {} entries and {} visible processes. Recorded {} warnings. The report shows up to 100 warnings.</p>", result.entries, result.processes, result.warning_count).unwrap();
    write_localized!(
        language,
        html,
        "<p>Firmas de módulos {} · clases en JAR revisadas {} · eventos de carga revisados {}.</p>",
        "<p>Module signatures {} · JAR classes inspected {} · class-load events inspected {}.</p>",
        result.dictionary.module_rules,
        result.module_stats.classes,
        result.module_stats.runtime_classes
    )
    .unwrap();
    html.push_str(language.text(
        "<details><summary>Carpetas de inicio</summary><ul>",
        "<details><summary>Scan roots</summary><ul>",
    ));
    for path in &result.roots {
        write!(
            html,
            r#"<li class="path">{}</li>"#,
            escape(&path.display().to_string())
        )
        .unwrap();
    }
    html.push_str(language.text(
        "</ul></details><details><summary>Cobertura por familia</summary><ul>",
        "</ul></details><details><summary>Coverage by family</summary><ul>",
    ));
    for entry in &result.dictionary.coverage {
        let coverage = match entry.coverage_status.as_str() {
            "verified" => language.text("Verificada", "Verified"),
            "partial" => language.text("Parcial", "Partial"),
            _ => language.text("Pendiente", "Pending"),
        };
        write!(
            html,
            "<li><strong>{}</strong> · {} · {} <small>{}</small></li>",
            escape(&entry.family),
            coverage,
            escape(&entry.notes),
            escape(&entry.source_url)
        )
        .unwrap();
    }
    html.push_str(language.text(
        "</ul></details><details><summary>Comprobaciones por regla</summary><ul>",
        "</ul></details><details><summary>Checks per rule</summary><ul>",
    ));
    for (id, stats) in &result.rule_stats {
        write_localized!(
            language,
            html,
            "<li><code>{}</code> · {} comprobaciones · {} coincidencias</li>",
            "<li><code>{}</code> · {} checks · {} matches</li>",
            escape(id),
            stats.checks,
            stats.matches
        )
        .unwrap();
    }
    html.push_str("</ul></details>");
    if !result.warnings.is_empty() {
        html.push_str(language.text(
            "<details open><summary>Avisos del análisis</summary><ul>",
            "<details open><summary>Scan warnings</summary><ul>",
        ));
        for warning in &result.warnings {
            write!(html, "<li>{}", escape(&warning.message)).unwrap();
            if let Some(path) = &warning.path {
                write!(
                    html,
                    r#" <code class="path">{}</code>"#,
                    escape(&path.display().to_string())
                )
                .unwrap();
            }
            html.push_str("</li>");
        }
        html.push_str("</ul></details>");
    }
    write!(
        html,
        "</section></main><script>{script}</script></body></html>"
    )
    .unwrap();
    html
}

fn render_instances(html: &mut String, result: &ScanResult, language: Language) {
    if !result.runtime_checked {
        return;
    }
    html.push_str(language.text(r#"<section aria-labelledby="instances-title"><h2 id="instances-title">Minecraft en ejecución</h2>
<p>La lista de arranque registra lo declarado por el cargador. Los registros de la JVM documentan eventos de carga. Una consulta jcmd muestra las clases presentes cuando respondió la JVM. Estas observaciones no acreditan uso.</p>"#, r#"<section aria-labelledby="instances-title"><h2 id="instances-title">Running Minecraft</h2>
<p>The startup list records what the loader declared. JVM logs record class-load events. A jcmd query shows the classes present when the JVM responded. Establishing use requires additional evidence.</p>"#));
    if result.jcmd_requested {
        html.push_str(language.text(
            "<p>Consulta experimental con jcmd solicitada.</p>",
            "<p>Experimental jcmd query requested.</p>",
        ));
    }
    if result.instances.is_empty() {
        html.push_str(language.text("<p>No se identificaron instancias. Consulta los avisos para revisar la cobertura.</p></section>", "<p>No instances were identified. Review the warnings for coverage details.</p></section>"));
        return;
    }
    html.push_str(language.text(r#"<div class="table-wrap" tabindex="0" role="region" aria-labelledby="instances-caption">
<table><caption id="instances-caption">Instancias identificadas durante el análisis</caption>
<thead><tr><th scope="col">Proceso e inicio</th><th scope="col">Carpeta y versión</th><th scope="col">Registro de arranque</th>"#, r#"<div class="table-wrap" tabindex="0" role="region" aria-labelledby="instances-caption">
<table><caption id="instances-caption">Instances identified during the scan</caption>
<thead><tr><th scope="col">Process and start time</th><th scope="col">Folder and version</th><th scope="col">Startup log</th>"#));
    if result.jcmd_requested {
        html.push_str(language.text(
            r#"<th scope="col">Consulta jcmd</th>"#,
            r#"<th scope="col">jcmd query</th>"#,
        ));
    }
    html.push_str("</tr></thead><tbody>");
    for instance in &result.instances {
        write!(
            html,
            r#"<tr><th scope="row">PID {}<br><time datetime="{}">{}</time></th><td>{}"#,
            instance.pid,
            instance.started_at.to_rfc3339(),
            instance
                .started_at
                .format(language.text("%d/%m/%Y %H:%M:%S UTC", "%Y-%m-%d %H:%M:%S UTC")),
            language.engine_label(instance.loader.label())
        )
        .unwrap();
        if let Some(version) = &instance.loader_version {
            let prefix = if instance.loader_version_source == Some("FancyModLoader") {
                " · FancyModLoader"
            } else {
                ""
            };
            write!(html, "{prefix} {}", escape(version)).unwrap();
            if instance.loader_version_source == Some("perfil") {
                html.push_str(language.text(" (perfil)", " (profile)"));
            }
        }
        if let Some(version) = &instance.game_version {
            write!(html, " · Minecraft {}", escape(version)).unwrap();
        }
        if let Some(version) = &instance.launch_version
            && instance.game_version.as_ref() != Some(version)
        {
            write!(html, " · Perfil {}", escape(version)).unwrap();
        }
        if let Some(launcher) = instance.launcher {
            let origin = match instance.launcher_source {
                Some("directory") => language.text(" (ruta)", " (directory)"),
                Some("parent_process") => language.text(" (proceso padre)", " (parent process)"),
                _ => "",
            };
            write!(html, " · {}{}", escape(launcher), origin).unwrap();
        }
        if let Some(path) = &instance.game_dir {
            write!(
                html,
                r#"<br><code class="path" dir="ltr">{}</code>"#,
                escape(&path.display().to_string())
            )
            .unwrap();
        }
        write!(
            html,
            "</td><td>{}",
            language.engine_label(instance.correlation.label())
        )
        .unwrap();
        if let Some(path) = &instance.startup_log {
            write!(
                html,
                r#"<br><code class="path" dir="ltr">{}</code>"#,
                escape(&path.display().to_string())
            )
            .unwrap();
        }
        html.push_str("</td>");
        if result.jcmd_requested {
            html.push_str("<td>");
            if let Some(jcmd) = &instance.jcmd {
                write!(html, "{}", escape(&jcmd.message)).unwrap();
                if let Some(version) = &jcmd.java_version {
                    write!(html, "<br>Java {}", escape(version)).unwrap();
                }
                if let Some(version) = &jcmd.jcmd_version {
                    write!(html, " · jcmd {}", escape(version)).unwrap();
                }
                if let Some(command) = &jcmd.command {
                    write!(html, "<br><code>{}</code>", escape(command)).unwrap();
                }
                write_localized!(
                    language,
                    html,
                    "<br>{} ms · {} clases · {} coincidencias",
                    "<br>{} ms · {} classes · {} matches",
                    jcmd.duration_ms,
                    jcmd.classes_examined,
                    jcmd.module_matches
                )
                .unwrap();
            } else {
                html.push_str(language.text("Consulta sin resultado.", "No query result."));
            }
            html.push_str("</td>");
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></div></section>");
}

fn category_tag(tag: &str, language: Language) -> &str {
    match tag {
        "combat" => language.text("Combate", "Combat"),
        "movement" => language.text("Movimiento", "Movement"),
        "misc" => language.text("Varios", "Miscellaneous"),
        "render" => "Render",
        "legit_ghost" => "Legit / Ghost",
        _ => tag,
    }
}

fn category_label(category: Category, language: Language) -> &'static str {
    match category {
        Category::Filename => language.text("Nombre", "Name"),
        Category::Path => language.text("Ruta", "Path"),
        Category::Sha256 => "SHA-256",
        Category::JarMetadata => language.text("Metadatos JAR", "JAR metadata"),
        Category::JarContent => language.text("Contenido JAR", "JAR content"),
        Category::LogPattern => language.text("Registro", "Log"),
        Category::Process => language.text("Proceso", "Process"),
        Category::Module => language.text("Módulo genérico", "Generic module"),
    }
}

fn escape(text: &str) -> String {
    let mut value = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => value.push_str("&amp;"),
            '<' => value.push_str("&lt;"),
            '>' => value.push_str("&gt;"),
            '"' => value.push_str("&quot;"),
            '\'' => value.push_str("&#39;"),
            _ => value.push(character),
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{Language, render};
    use ezcatch_core::{
        dictionary_store::Store,
        scan::{Options, Profile, run},
    };
    use std::{path::Path, sync::atomic::AtomicBool};

    #[test]
    fn renders_reports_and_filter_labels_in_both_languages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(root.join("dictionary"), temp.path().join("data"));
        let mut result = run(
            store.status().1.unwrap(),
            &Options {
                profile: Profile::Moderate,
                roots: vec![root.join("tests/fixtures/minecraft")],
                discover: false,
                active_instances: false,
                read_class_logs: false,
                inspect_jvm: false,
            },
            &AtomicBool::new(false),
            |_| {},
        );
        assert!(!result.findings.is_empty());

        let spanish = render(&result, Language::Es);
        assert!(spanish.contains("<html lang=\"es\">"));
        assert!(spanish.contains("<option>Media</option>"));
        assert!(spanish.contains("data-confidence=\"Media\""));
        assert!(spanish.contains("Exacto: fabric:meteor-client"));

        Language::En.localize_evidence(&mut result);
        let english = render(&result, Language::En);
        assert!(english.contains("<html lang=\"en\">"));
        assert!(english.contains("<option>Medium</option>"));
        assert!(english.contains("data-confidence=\"Medium\""));
        assert!(english.contains("Exact: fabric:meteor-client"));
        assert!(english.contains("Review each finding in context."));
    }

    #[test]
    fn escapes_untrusted_text_and_attributes() {
        assert_eq!(
            super::escape(r#"<img src="x" onerror='x'>&"#),
            "&lt;img src=&quot;x&quot; onerror=&#39;x&#39;&gt;&amp;"
        );
    }
}
