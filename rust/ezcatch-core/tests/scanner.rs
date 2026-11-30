use ezcatch_core::dictionary::{Category, Confidence, Dictionary};
use ezcatch_core::dictionary_store::{Selection, Store};
use ezcatch_core::scan::{Options, Profile, ScanResult, run, run_with_workers};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use zip::write::SimpleFileOptions;

const DICTIONARY: &str = include_str!("../../../dictionary/dictionary.json");

fn selection(text: &[u8]) -> Selection {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("dictionary.json"), text).unwrap();
    let store = Store::new(directory.path().to_owned(), directory.path().join("data"));
    store.status().1.unwrap()
}

fn analyze(root: &Path, profile: Profile, dictionary: &[u8], cancelled: bool) -> ScanResult {
    run(
        selection(dictionary),
        &Options {
            profile,
            roots: vec![root.to_owned()],
            discover: false,
            active_instances: false,
            read_class_logs: false,
            inspect_jvm: false,
        },
        &AtomicBool::new(cancelled),
        |_| {},
    )
}

fn jar(path: &Path, id: &str) {
    let mut archive = zip::ZipWriter::new(File::create(path).unwrap());
    archive
        .start_file("fabric.mod.json", SimpleFileOptions::default())
        .unwrap();
    archive
        .write_all(json!({"id": id, "schemaVersion": 1}).to_string().as_bytes())
        .unwrap();
    archive.finish().unwrap();
}

#[test]
fn published_rules_validate_and_have_unique_families() {
    let dictionary = Dictionary::parse(DICTIONARY.as_bytes()).unwrap();
    assert!(dictionary.rules.len() >= 25);
    for family in [
        "Boze",
        "Mio",
        "Future",
        "Meteor Client",
        "Wurst",
        "LiquidBounce",
        "Meteorist",
    ] {
        assert!(
            dictionary
                .rules
                .iter()
                .any(|rule| rule.rule.family == family)
        );
    }
    assert_eq!(
        dictionary
            .rules
            .iter()
            .filter(|rule| rule.rule.confidence == Confidence::Confirmed)
            .count(),
        4
    );
}

#[test]
fn disabled_empty_duplicate_unknown_and_invalid_regex_are_reported() {
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    dictionary["rules"] = json!([]);
    dictionary
        .as_object_mut()
        .unwrap()
        .remove("module_detection");
    assert!(
        Dictionary::parse(dictionary.to_string().as_bytes())
            .unwrap()
            .usable()
            .is_err()
    );
    for change in [
        |rule: &mut Value| rule["pattern"] = json!("^(broken$"),
        |rule: &mut Value| rule["category"] = json!("unknown"),
        |rule: &mut Value| rule["confidence"] = json!("confirmed"),
    ] {
        let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
        let rule = dictionary["rules"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|rule| rule["id"] == "boze-loader-name")
            .unwrap();
        change(rule);
        assert!(Dictionary::parse(dictionary.to_string().as_bytes()).is_err());
    }
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    let clone = dictionary["rules"][0].clone();
    dictionary["rules"].as_array_mut().unwrap().push(clone);
    assert!(Dictionary::parse(dictionary.to_string().as_bytes()).is_err());
    assert!(Dictionary::parse(b"{").is_err());
}

#[test]
fn distinct_families_need_artifact_context() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    for name in ["mio", "future", "boze", "mio-fabric"] {
        fs::write(mods.join(name), b"inocuo").unwrap();
    }
    fs::write(root.path().join("mio"), b"inocuo").unwrap();
    fs::create_dir(root.path().join("mio-fabric")).unwrap();
    fs::create_dir(root.path().join("Future")).unwrap();
    fs::create_dir(root.path().join("boze")).unwrap();
    let negative = analyze(root.path(), Profile::Basic, DICTIONARY.as_bytes(), false);
    assert!(negative.findings.is_empty());
    fs::create_dir(root.path().join("mio-fabric/presets")).unwrap();
    fs::write(root.path().join("Future/command_prefix.txt"), b"").unwrap();
    jar(&mods.join("boze-loader-1.2.3.jar"), "fixture-clean");
    let positive = analyze(root.path(), Profile::Basic, DICTIONARY.as_bytes(), false);
    let families: Vec<_> = positive
        .findings
        .iter()
        .map(|finding| finding.evidence[0].family.as_str())
        .collect();
    for family in ["Boze", "Mio", "Future"] {
        assert!(families.contains(&family));
    }
    assert_eq!(families.len(), 3);
}

#[test]
fn metadata_and_profile_scope_report_files_and_safe_logs() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    fs::create_dir(root.path().join("logs")).unwrap();
    jar(&mods.join("renamed.jar"), "meteor-client");
    jar(&mods.join("disabled.jar.disabled"), "liquidbounce");
    fs::write(mods.join("invalid.jar"), b"inocuo").unwrap();
    let log = "[12:00:00] [main/INFO]: Loading 2 mods:\n\t- wurst 1.0\n\t- minecraft 1.0\n[12:00:01] [main/INFO]: [CHAT] palabra-privada: wurst\n\t- meteor-client 1.0\n";
    fs::write(root.path().join("logs/latest.log"), log).unwrap();
    let basic = analyze(root.path(), Profile::Basic, DICTIONARY.as_bytes(), false);
    assert_eq!(basic.findings.len(), 1);
    assert!(basic.incomplete);
    assert_eq!(
        basic.findings[0].evidence[0].category,
        Category::JarMetadata
    );
    let moderate = analyze(root.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(moderate.findings.len(), 3);
    assert!(
        moderate
            .warnings
            .iter()
            .any(|warning| warning.code == "archivo_comprimido_omitido")
    );
    let hit = moderate
        .findings
        .iter()
        .find(|finding| finding.name == "latest.log")
        .unwrap();
    assert_eq!(hit.evidence.len(), 1);
    assert_eq!(hit.evidence[0].family, "Wurst");
    assert_eq!(hit.evidence[0].line, Some(2));
    assert_eq!(hit.evidence[0].log_time.as_deref(), Some("12:00:00"));
    assert!(
        !serde_json::to_string(&moderate)
            .unwrap()
            .contains("palabra-privada")
    );
}

#[test]
fn hash_survives_rename_and_deduplicates_evidence() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    let bytes = "muestra sintética de EZCatch".as_bytes();
    fs::write(mods.join("renamed.bin"), bytes).unwrap();
    jar(&mods.join("a.jar"), "wurst");
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    let template = dictionary["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rule| rule["id"] == "wurst-fabric-id")
        .unwrap()
        .clone();
    let mut hash = template.clone();
    hash["id"] = json!("test-hash");
    hash["category"] = json!("sha256");
    hash["pattern"] = json!(format!("{:x}", Sha256::digest(bytes)));
    hash["confidence"] = json!("confirmed");
    hash["release_tag"] = json!("synthetic");
    hash["artifact_name"] = json!("fixture.bin");
    let mut name = template;
    name["id"] = json!("test-name");
    name["category"] = json!("filename");
    name["pattern"] = json!("renamed.bin");
    dictionary["rules"]
        .as_array_mut()
        .unwrap()
        .extend([hash, name]);
    let result = analyze(
        root.path(),
        Profile::Basic,
        dictionary.to_string().as_bytes(),
        false,
    );
    assert_eq!(result.findings.len(), 2);
    assert_eq!(result.findings[0].name, "renamed.bin");
    assert_eq!(result.findings[0].confidence, Confidence::Confirmed);
    assert_eq!(result.findings[0].evidence.len(), 2);
    assert_eq!(result.findings[0].evidence[0].rule_id, "test-hash");
}

#[test]
fn cancellation_reports_partial_results() {
    let root = tempfile::tempdir().unwrap();
    let result = analyze(root.path(), Profile::Deep, DICTIONARY.as_bytes(), true);
    assert!(result.cancelled && result.incomplete);
    assert_eq!(result.files, 0);
}

#[cfg(windows)]
#[test]
fn junctions_are_not_descended() {
    let root = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    jar(&external.path().join("elsewhere.jar"), "meteor-client");
    let link = root.path().join("mods");
    let output = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/j"])
        .arg(&link)
        .arg(external.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let result = analyze(root.path(), Profile::Deep, DICTIONARY.as_bytes(), false);
    assert!(result.findings.is_empty());
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.code == "enlace_omitido")
    );
    fs::remove_dir(link).unwrap();
}

#[test]
fn filename_word_and_regex_match_without_hashes_or_mod_ids() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    dictionary["rules"].as_array_mut().unwrap().retain(|rule| {
        matches!(
            rule["id"].as_str(),
            Some("meteor-client-filename-word" | "meteorist-filename-version")
        )
    });

    for name in [
        "respaldo_MeTeOr-client-1.JAR.DISABLED",
        "granmeteor-client.jar",
        "meteor-clientele.jar",
        "ñmeteor-client.jar",
        "meteor-client.txt",
        "meteor-client.xjar",
        "meteor-client.jar.exe",
        "meteorist-26.3-2.jar",
        "otro-meteorist-26.3-2.jar",
        "meteorist-demo.jar",
    ] {
        fs::write(mods.join(name), b"inocuo").unwrap();
    }
    let scan = analyze(
        root.path(),
        Profile::Moderate,
        dictionary.to_string().as_bytes(),
        false,
    );
    assert_eq!(scan.findings.len(), 2);
    let word = scan
        .findings
        .iter()
        .find(|item| item.name.starts_with("respaldo_"))
        .unwrap();
    let regex = scan
        .findings
        .iter()
        .find(|item| item.name == "meteorist-26.3-2.jar")
        .unwrap();
    assert_eq!(word.evidence[0].criterion, "Palabra: meteor-client");
    assert_eq!(word.confidence, Confidence::Low);
    assert!(regex.evidence[0].criterion.starts_with("Regex:"));
    assert_eq!(regex.confidence, Confidence::Medium);
    assert!(
        scan.findings
            .iter()
            .all(|item| item.evidence[0].sha256.is_none())
    );
}

#[test]
fn log_words_match_fabric_id_in_context_without_copying_log_text() {
    let root = tempfile::tempdir().unwrap();
    let logs = root.path().join("logs");
    fs::create_dir(&logs).unwrap();
    fs::write(
        logs.join("latest.log"),
        concat!(
            "[12:00:00] [main/INFO]: Loading 3 mods:\n",
            "\t- otro meteor-client\n",
            "\t- meteor-clients 1.0\n",
            "\t   \\-- meteor-client 1.2\n",
            "[12:00:01] [main/INFO]: [CHAT] mensaje ajeno: meteor-client\n",
            "\t- meteor-client 1.0\n",
        ),
    )
    .unwrap();
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    let rules = dictionary["rules"].as_array_mut().unwrap();
    rules.retain(|rule| rule["id"] == "meteor-client-fabric-log");
    rules[0]["pattern_type"] = json!("word");
    rules[0]["pattern"] = json!("meteor-client");
    let scan = analyze(
        root.path(),
        Profile::Moderate,
        dictionary.to_string().as_bytes(),
        false,
    );
    assert_eq!(scan.findings.len(), 1);
    assert_eq!(scan.findings[0].evidence.len(), 1);
    assert_eq!(scan.findings[0].evidence[0].line, Some(4));
    assert_eq!(
        scan.findings[0].evidence[0].criterion,
        "Palabra: meteor-client"
    );
    assert!(
        !serde_json::to_string(&scan)
            .unwrap()
            .contains("mensaje ajeno")
    );
}

#[test]
fn word_rules_require_an_explicit_context_and_low_confidence() {
    let mut dictionary: Value = serde_json::from_str(DICTIONARY).unwrap();
    let rules = dictionary["rules"].as_array_mut().unwrap();
    rules.retain(|rule| rule["id"] == "meteor-client-filename-word");
    for change in [
        |rule: &mut Value| {
            rule.as_object_mut().unwrap().remove("extensions");
        },
        |rule: &mut Value| {
            rule["confidence"] = json!("medium");
        },
        |rule: &mut Value| {
            rule["pattern"] = json!("mio");
        },
    ] {
        let mut invalid = dictionary.clone();
        change(&mut invalid["rules"][0]);
        assert!(Dictionary::parse(invalid.to_string().as_bytes()).is_err());
    }
}

#[test]
fn forge_classic_and_renamed_archives_keep_valid_metadata_despite_other_errors() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();

    let legacy = mods.join("copia.bin");
    let mut archive = zip::ZipWriter::new(File::create(&legacy).unwrap());
    archive
        .start_file("mcmod.info", SimpleFileOptions::default())
        .unwrap();
    archive
        .write_all(br#"[{"modid":"kamiblue"},{"modid":"earthhack"}]"#)
        .unwrap();
    archive.finish().unwrap();

    let mixed = mods.join("combinado.jar");
    let mut archive = zip::ZipWriter::new(File::create(&mixed).unwrap());
    archive
        .start_file("fabric.mod.json", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(br#"{"id":"blackout"}"#).unwrap();
    archive
        .start_file("quilt.mod.json", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"{").unwrap();
    archive
        .start_file("mcmod.info", SimpleFileOptions::default())
        .unwrap();
    archive
        .write_all(br#"{"modList":[{"modid":"salhack"}]}"#)
        .unwrap();
    archive.finish().unwrap();

    let basic = analyze(root.path(), Profile::Basic, DICTIONARY.as_bytes(), false);
    assert_eq!(basic.findings.len(), 1);

    let scan = analyze(root.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(scan.findings.len(), 2);
    for (name, families) in [
        ("copia.bin", ["KAMI Blue", "3arthh4ck"]),
        ("combinado.jar", ["BlackOut", "SalHack"]),
    ] {
        let finding = scan.findings.iter().find(|item| item.name == name).unwrap();
        for family in families {
            assert!(finding.evidence.iter().any(|item| item.family == family));
        }
    }
    assert!(
        scan.warnings
            .iter()
            .any(|warning| warning.code == "metadatos_parciales")
    );
}

#[test]
fn multiple_workers_preserve_results_and_cancel_at_a_batch_boundary() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    for index in 0..50 {
        jar(&mods.join(format!("sample-{index}.jar")), "orion");
    }
    fs::write(mods.join("corrupt.jar"), b"inocuo").unwrap();

    let options = Options {
        profile: Profile::Moderate,
        roots: vec![root.path().to_owned()],
        discover: false,
        active_instances: false,
        read_class_logs: false,
        inspect_jvm: false,
    };
    let cancel = AtomicBool::new(false);
    let serial = run_with_workers(
        selection(DICTIONARY.as_bytes()),
        &options,
        &cancel,
        Some(1),
        |_| {},
    );
    let parallel = run_with_workers(
        selection(DICTIONARY.as_bytes()),
        &options,
        &cancel,
        Some(4),
        |_| {},
    );
    assert_eq!(serial.workers, 1);
    assert_eq!(parallel.workers, 4);
    assert_eq!(serial.findings.len(), 50);
    assert_eq!(serial.files, parallel.files);
    assert_eq!(serial.warning_count, parallel.warning_count);
    assert_eq!(
        serde_json::to_value(serial.findings).unwrap(),
        serde_json::to_value(parallel.findings).unwrap()
    );
    assert_eq!(
        serde_json::to_value(serial.rule_stats).unwrap(),
        serde_json::to_value(parallel.rule_stats).unwrap()
    );
    assert_eq!(
        serde_json::to_value(serial.warnings).unwrap(),
        serde_json::to_value(parallel.warnings).unwrap()
    );

    let partial = run_with_workers(
        selection(DICTIONARY.as_bytes()),
        &options,
        &cancel,
        Some(4),
        |progress| {
            if progress.files >= 16 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
    );
    assert!(partial.cancelled && partial.incomplete);
    assert!(!partial.findings.is_empty());
    assert_eq!(partial.files, 16);
}

type ZipEntries<'a> = &'a [(&'a str, &'a [u8])];

fn zip_bytes(entries: ZipEntries<'_>, compression: zip::CompressionMethod) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(compression);
    for (name, bytes) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[test]
fn baritone_signatures_separate_meteor_fork_from_client_and_dependencies() {
    let root = tempfile::tempdir().unwrap();
    let samples: &[(&str, ZipEntries<'_>, &[&str])] = &[
        ("renamed-base.jar", &[("fabric.mod.json", br#"{"id":"baritone"}"#)], &["baritone-fabric-id"]),
        ("renamed-forge.jar", &[("META-INF/mods.toml", b"[[mods]]\nmodId=\"baritoe\"\n")], &["baritone-forge-loader-id"]),
        ("renamed-neoforge.jar", &[("META-INF/neoforge.mods.toml", b"[[mods]]\nmodId=\"baritoe\"\n")], &["baritone-forge-loader-id"]),
        ("renamed-fork.jar", &[
            ("fabric.mod.json", br#"{"id":"baritone-meteor","name":"Baritone","depends":{"meteor-client":"*"}}"#),
            ("mixins.baritone-meteor.json", br#"{"package":"baritone.launch.mixins","client":["Example"]}"#),
        ], &["baritone-meteor-fabric-id", "baritone-meteor-mixin"]),
        ("renamed-fork-content.jar", &[
            ("fabric.mod.json", br#"{"id":"unrelated"}"#),
            ("mixins.baritone-meteor.json", br#"{"package":"baritone.launch.mixins","client":["Example"]}"#),
        ], &["baritone-meteor-mixin"]),
        ("baritone-meteor.jar", &[
            ("fabric.mod.json", br#"{"id":"unrelated","depends":{"baritone":"*","baritone-meteor":"*"},"mixins":["mixins.baritone-meteor.json"]}"#),
        ], &[]),
    ];
    for (name, entries, _) in samples {
        fs::write(
            root.path().join(name),
            zip_bytes(entries, zip::CompressionMethod::Stored),
        )
        .unwrap();
    }

    let scan = analyze(root.path(), Profile::Deep, DICTIONARY.as_bytes(), false);
    for (name, _, expected) in samples {
        let mut rules: Vec<_> = scan
            .findings
            .iter()
            .find(|finding| finding.name == *name)
            .into_iter()
            .flat_map(|finding| &finding.evidence)
            .map(|item| item.rule_id.as_str())
            .collect();
        rules.sort_unstable();
        assert_eq!(rules, *expected, "{name}");
    }
}

#[test]
fn known_client_coverage_keeps_filenames_paths_and_loader_ids_distinct() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("versions/1.21.4-Aristois");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("1.21.4-Aristois.json"), b"{}").unwrap();
    fs::write(profile.join("readme.json"), b"{}").unwrap();
    fs::write(root.path().join("1.21.4-Aristois.json"), b"{}").unwrap();

    let samples: &[(&str, ZipEntries<'_>, &str)] = &[
        (
            "DOOMSDAY.jar",
            &[("readme.txt", b"synthetic")],
            "doomsday-loader-filename",
        ),
        (
            "Impact-4.9.1-1.16.5.jar",
            &[("readme.txt", b"synthetic")],
            "impact-release-filename",
        ),
        (
            "sample-a.jar",
            &[("mcmod.info", br#"[{"modid":"seppukumod"}]"#)],
            "seppuku-forge-id",
        ),
        (
            "sample-b.jar",
            &[("mcmod.info", br#"[{"modid":"momentum"}]"#)],
            "momentum-forge-id",
        ),
        (
            "sample-c.jar",
            &[("fabric.mod.json", br#"{"id":"kami"}"#)],
            "kami-fabric-id",
        ),
        ("Doomsday-notes.jar", &[("readme.txt", b"synthetic")], ""),
        ("Impact-utils.jar", &[("readme.txt", b"synthetic")], ""),
        ("EMC.jar", &[("fabric.mod.json", br#"{"id":"emc"}"#)], ""),
        (
            "sample-d.jar",
            &[
                (
                    "fabric.mod.json",
                    br#"{"id":"momentum","depends":{"kami":"*"}}"#,
                ),
                (
                    "mcmod.info",
                    br#"[{"modid":"kami","dependencies":["seppukumod"]}]"#,
                ),
            ],
            "",
        ),
    ];
    for (name, entries, _) in samples {
        fs::write(
            root.path().join(name),
            zip_bytes(entries, zip::CompressionMethod::Stored),
        )
        .unwrap();
    }

    let scan = analyze(root.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(scan.findings.len(), 6);
    assert_eq!(
        scan.findings
            .iter()
            .flat_map(|item| &item.evidence)
            .filter(|item| item.rule_id == "aristois-version-profile")
            .count(),
        1
    );
    for (name, _, expected) in samples {
        let actual = scan.findings.iter().find(|item| item.name == *name);
        if expected.is_empty() {
            assert!(actual.is_none(), "unexpected finding for {name}");
        } else {
            let evidence = &actual
                .unwrap_or_else(|| panic!("missing finding for {name}"))
                .evidence;
            assert_eq!(evidence.len(), 1, "{name}");
            assert_eq!(evidence[0].rule_id, *expected, "{name}");
        }
    }
}

#[test]
fn catalog_extension_detects_renamed_archives_and_ignores_references() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    let samples: &[(&str, ZipEntries<'_>, &str)] = &[
        ("legacy.jar", &[("mcmod.info", br#"[{"modid":"liquidbounce"}]"#)], "liquidbounce-legacy-forge-id"),
        ("archive-a.jar", &[("mcmod.info", br#"[{"modid":"fdpclient"}]"#)], "fdpclient-forge-id"),
        ("archive-b.jar", &[("mcmod.info", br#"[{"modid":"forgewurst"}]"#)], "forgewurst-forge-id"),
        ("archive-c.jar", &[("mcmod.info", br#"[{"modid":"ares"}]"#)], "ares-forge-id"),
        ("archive-d.jar", &[("fabric.mod.json", br#"{"id":"ares"}"#)], "ares-fabric-id"),
        ("archive-e.jar", &[
            ("fabric.mod.json", br#"{"id":"renamed","mixins":["sample.mixins.json"]}"#),
            ("sample.mixins.json", br#"{"package":"dev.tigr.ares.fabric.mixin","mixins":[]}"#),
        ], "ares-fabric-mixin-package"),
        ("neutral.jar", &[
            ("fabric.mod.json", br#"{"id":"fdpclient","depends":{"ares":"*"}}"#),
            ("mcmod.info", br#"[{"modid":"neutral","dependencies":["liquidbounce","forgewurst","ares"],"description":"FDPClient and ForgeWurst integration"}]"#),
            ("example/modules/AutoReconnectHack.class", b""),
            ("example/modules/AutoRespawnHack.class", b""),
            ("example/modules/AutoToolHack.class", b""),
        ], ""),
    ];
    for (name, entries, _) in samples {
        fs::write(
            mods.join(name),
            zip_bytes(entries, zip::CompressionMethod::Stored),
        )
        .unwrap();
    }

    let scan = analyze(root.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    for (name, _, expected) in samples {
        let finding = scan.findings.iter().find(|item| item.name == *name);
        if expected.is_empty() {
            assert!(finding.is_none(), "unexpected finding for {name}");
        } else {
            let rules: Vec<_> = finding
                .unwrap_or_else(|| panic!("missing finding for {name}"))
                .evidence
                .iter()
                .map(|item| item.rule_id.as_str())
                .collect();
            assert_eq!(rules, [*expected], "{name}");
        }
    }
}

#[test]
fn renamed_jar_uses_own_fields_and_leaves_dependency_and_addon_unattributed() {
    let temp = tempfile::tempdir().unwrap();
    let mods = temp.path().join("mods");
    fs::create_dir(&mods).unwrap();
    let samples: &[(&str, ZipEntries<'_>)] = &[
        ("renamed.jar", &[
            ("fabric.mod.json", br#"{"id":"rewritten-id","name":"Meteor Client","entrypoints":{"client":[{"adapter":"default","value":"meteordevelopment.meteorclient.MeteorClient::init"}]}}"#),
            ("meteordevelopment/meteorclient/MeteorClient.class", &[0xca, 0xfe, 0xba, 0xbe]),
            ("meteor-client.mixins.json", br#"{"package":"meteordevelopment.meteorclient.mixin","plugin":"meteordevelopment.meteorclient.MixinPlugin","client":["Example"]}"#),
            ("assets/meteor-client/icon.png", b"fixture image"),
        ]),
        ("addon.jar", &[
            ("fabric.mod.json", br#"{"id":"custom-addon","name":"Meteor Client Add-on","description":"For Meteor Client","depends":{"meteor-client":"*"},"entrypoints":{"client":["meteordevelopment.meteorclient.MeteorClient"]}}"#),
            ("addon/example/Adapter.class", b"meteordevelopment.meteorclient.MeteorClient"),
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\nClass-Path: meteor-client.jar\r\n\r\nName: addon\r\nMain-Class: meteordevelopment.meteorclient.MeteorClient\r\n"),
            ("notes.txt", b"Meteor Client"),
        ]),
        ("name-only.jar", &[("fabric.mod.json", br#"{"name":"Meteor Client"}"#)]),
        ("malformed.jar", &[
            ("fabric.mod.json", b"{"),
            ("assets/meteor-client/icon.png", b"fixture image"),
        ]),
    ];
    for (name, entries) in samples {
        fs::write(
            mods.join(name),
            zip_bytes(entries, zip::CompressionMethod::Stored),
        )
        .unwrap();
    }
    let scan = analyze(temp.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(scan.findings.len(), 3);
    let name_only = scan
        .findings
        .iter()
        .find(|finding| finding.name == "name-only.jar")
        .unwrap();
    assert_eq!(name_only.confidence, Confidence::Low);
    assert_eq!(name_only.evidence.len(), 1);
    let renamed = scan
        .findings
        .iter()
        .find(|finding| finding.name == "renamed.jar")
        .unwrap();
    assert_eq!(renamed.confidence, Confidence::Medium);
    for id in [
        "meteor-declared-name",
        "meteor-main-class",
        "meteor-main-package",
        "meteor-client-entrypoint",
        "meteor-mixin-config",
        "meteor-mixin-package",
        "meteor-mixin-plugin",
        "meteor-icon-resource",
    ] {
        assert!(
            renamed
                .evidence
                .iter()
                .any(|e| e.rule_id == id && e.jar_entry.is_some()),
            "{id}"
        );
    }
    assert!(
        !renamed
            .evidence
            .iter()
            .any(|e| e.category == Category::JarMetadata)
    );
    assert!(
        scan.warnings
            .iter()
            .any(|warning| warning.code == "metadatos_parciales")
    );
}

#[test]
fn nested_jars_are_attributed_to_their_own_members_and_expansion_limits_are_reported() {
    let temp = tempfile::tempdir().unwrap();
    let nested = zip_bytes(
        &[(
            "fabric.mod.json",
            br#"{"id":"meteor-client","name":"Meteor Client"}"#,
        )],
        zip::CompressionMethod::Stored,
    );
    let wrapper = zip_bytes(
        &[
            (
                "fabric.mod.json",
                br#"{"id":"clean-wrapper","jars":[{"file":"META-INF/jars/inner.jar"}]}"#,
            ),
            ("META-INF/jars/inner.jar", &nested),
            ("broken.jar", b"not a zip"),
            ("META-INF/MANIFEST.MF", &vec![b'a'; 70 * 1024]),
        ],
        zip::CompressionMethod::Deflated,
    );
    fs::write(temp.path().join("wrapper.jar"), &wrapper).unwrap();
    fs::write(temp.path().join("bad.jar"), b"not zip").unwrap();
    let far = zip_bytes(&[("level3.jar", &nested)], zip::CompressionMethod::Stored);
    let middle = zip_bytes(&[("level2.jar", &far)], zip::CompressionMethod::Stored);
    let outside = zip_bytes(&[("level1.jar", &middle)], zip::CompressionMethod::Stored);
    fs::write(temp.path().join("depth.jar"), outside).unwrap();
    // An oversized compression ratio is rejected even when the file is below the size cap.
    let ratio = zip_bytes(
        &[("repeat.jar", &vec![b'0'; 512 * 1024])],
        zip::CompressionMethod::Deflated,
    );
    fs::write(temp.path().join("ratio.jar"), ratio).unwrap();
    let scan = analyze(temp.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(scan.findings.len(), 1);
    let finding = &scan.findings[0];
    assert_eq!(finding.name, "wrapper.jar!/META-INF/jars/inner.jar");
    assert_eq!(
        finding.path.as_deref(),
        Some(temp.path().join("wrapper.jar").as_path())
    );
    assert!(
        finding
            .evidence
            .iter()
            .all(|record| record.archive_member.as_deref() == Some("META-INF/jars/inner.jar"))
    );
    for substring in [
        "MANIFEST.MF",
        "broken.jar",
        "límite de JAR anidados",
        "compresión",
    ] {
        assert!(
            scan.warnings
                .iter()
                .any(|warning| warning.message.contains(substring)),
            "{substring}"
        );
    }
    assert!(
        scan.warnings
            .iter()
            .any(|w| w.code == "archivo_comprimido_omitido")
    );
}

#[test]
fn dictionary_targeted_aliases_regex_and_loader_display_names() {
    let mut dict: Value = serde_json::from_str(DICTIONARY).unwrap();
    let template = dict["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rule| rule["id"] == "meteor-declared-name")
        .unwrap()
        .clone();
    let mut exact = template.clone();
    exact["id"] = json!("test-name-alias");
    exact["pattern"] = json!("Fixture Official");
    exact["aliases"] = json!(["Fixture Alias"]);
    let mut regex = template.clone();
    regex["id"] = json!("test-name-regex");
    regex["pattern_type"] = json!("regex");
    regex["pattern"] = json!(r"^Fixture Archive [0-9]+$");
    regex["confidence"] = json!("medium");
    let mut word = template.clone();
    word["id"] = json!("test-name-word");
    word["pattern_type"] = json!("word");
    word["pattern"] = json!("Fixture Word");
    let mut manifest = template;
    manifest["id"] = json!("test-manifest");
    manifest["jar_field"] = json!("manifest");
    manifest["pattern"] = json!("implementation-title=Fixture Manifest");
    dict["rules"]
        .as_array_mut()
        .unwrap()
        .extend([exact, regex, word, manifest]);
    let temp = tempfile::tempdir().unwrap();
    let samples: &[(&str, &str, &[u8], &str)] = &[
        ("quilt.jar", "quilt.mod.json", br#"{"quilt_loader":{"id":"renamed","metadata":{"name":"Fixture Alias"}}}"#, "test-name-alias"),
        ("classic.jar", "mcmod.info", br#"{"modList":[{"modid":"renamed","name":"Fixture Archive 12"}]}"#, "test-name-regex"),
        ("forge.jar", "META-INF/mods.toml", b"[[mods]]\nmodId = 'renamed'\ndisplayName = 'Fixture Official'\n[[dependencies.renamed]]\nmodId = 'meteor-client'\n", "test-name-alias"),
        ("neoforge.jar", "META-INF/neoforge.mods.toml", b"[[mods]]\nmodId = 'renamed'\ndisplayName = 'Variant / Fixture Word / v2'\n", "test-name-word"),
        ("manifest.jar", "META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\nImplementation-Title: Fixture \r\n Manifest\r\n", "test-manifest"),
    ];
    for (name, entry, bytes, _) in samples {
        fs::write(
            temp.path().join(name),
            zip_bytes(&[(entry, bytes)], zip::CompressionMethod::Stored),
        )
        .unwrap();
    }
    let result = analyze(
        temp.path(),
        Profile::Basic,
        dict.to_string().as_bytes(),
        false,
    );
    assert_eq!(result.findings.len(), samples.len());
    for (name, _, _, rule) in samples {
        let finding = result
            .findings
            .iter()
            .find(|finding| &finding.name == name)
            .unwrap();
        assert_eq!(finding.confidence, Confidence::Low);
        assert_eq!(finding.evidence.len(), 1);
        assert_eq!(&finding.evidence[0].rule_id, rule);
    }
    // jar_field is mandatory for the new category only.
    dict["rules"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("jar_field");
    assert!(Dictionary::parse(dict.to_string().as_bytes()).is_err());
}

#[test]
fn module_labels_are_case_and_separator_insensitive_with_multiple_categories() {
    let dictionary = Dictionary::parse(DICTIONARY.as_bytes()).unwrap();
    let index = dictionary.modules;
    let id = index.label_match("KillAura").unwrap();
    for label in [
        "killaura",
        "kill aura",
        "Kill aura",
        "kill_aura",
        "kill-aura",
    ] {
        assert_eq!(index.label_match(label), Some(id));
    }
    for label in [
        "KillAuraDetector",
        "AlmostKillAura",
        "Speed",
        "Aura",
        "Freecam",
        "HUD",
    ] {
        assert!(index.label_match(label).is_none(), "{label}");
    }
    assert_eq!(
        index.label_match("InvMove"),
        index.label_match("Inventory Move")
    );
    let mace = index.rule(index.label_match("AutoMace").unwrap());
    assert!(mace.categories.iter().any(|category| category == "combat"));
    assert!(
        mace.categories
            .iter()
            .any(|category| category == "legit_ghost")
    );
}

#[test]
fn structural_modules_require_distinct_correlated_classes_from_the_same_jar() {
    let root = tempfile::tempdir().unwrap();
    let mods = root.path().join("mods");
    fs::create_dir(&mods).unwrap();
    let fixtures: &[(&str, ZipEntries<'_>)] = &[
        ("renamed.jar", &[
            ("custom/features/ModuleKillAura.class", b""),
            ("custom/features/KillAura$Settings.class", b""),
            ("custom/features/AutoCrystalKt.class", b""),
            ("obfuscated/AutoMaceModule.class", b""),
        ]),
        ("accessibility.jar", &[
            ("helper/accessibility/features/KillAura.class", b""),
            ("helper/accessibility/features/AutoCrystal.class", b""),
            ("helper/features/Freecam.class", b""),
            ("helper/features/Zoom.class", b""),
        ]),
        ("same-class.jar", &[("client/modules/KillAura$AutoCrystal.class", b"")]),
        ("only-one.jar", &[("client/modules/KillAura$1.class", b"")]),
        ("elsewhere.jar", &[("client/modules/AutoCrystal.class", b"")]),
        ("substrings.jar", &[
            ("client/modules/KillAuraDetector.class", b""),
            ("client/modules/AlmostAutoCrystal.class", b""),
        ]),
        ("metadata-ref.jar", &[
            ("fabric.mod.json", br#"{"id":"clean","name":"Ordinary","description":"Kill Aura","depends":{"autocrystal":"*"} }"#),
            ("notes.txt", b"KillAura AutoCrystal"),
        ]),
    ];
    for (name, entries) in fixtures {
        fs::write(
            mods.join(name),
            zip_bytes(entries, zip::CompressionMethod::Stored),
        )
        .unwrap();
    }
    let report = analyze(root.path(), Profile::Basic, DICTIONARY.as_bytes(), false);
    assert_eq!(report.findings.len(), 1);
    let finding = &report.findings[0];
    assert_eq!(finding.name, "renamed.jar");
    assert_eq!(finding.confidence, Confidence::Medium);
    assert_eq!(finding.evidence.len(), 3);
    assert!(finding.evidence.iter().all(|e| e.family.is_empty()
        && e.module.as_ref().is_some_and(|m| m.structural_modules == 3)
        && e.jar_entry.is_some()));
    assert!(
        finding
            .evidence
            .iter()
            .any(|e| e.observed == "custom.features.ModuleKillAura")
    );
}

#[test]
fn module_configuration_keys_are_weak_and_nested_members_are_independent() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("config")).unwrap();
    fs::write(
        root.path().join("config/client.json"),
        br#"{"modules":{"kill aura":{"note":"private"},"Auto Crystal":{"enabled":false}}}"#,
    )
    .unwrap();
    fs::write(
        root.path().join("config/plain.json"),
        br#"{"description":"KillAura AutoCrystal"}"#,
    )
    .unwrap();
    let first = zip_bytes(
        &[("testclient/modules/KillAura.class", b"")],
        zip::CompressionMethod::Stored,
    );
    let second = zip_bytes(
        &[("testclient/modules/AutoCrystal.class", b"")],
        zip::CompressionMethod::Stored,
    );
    let multi = zip_bytes(
        &[("a.jar", &first), ("b.jar", &second)],
        zip::CompressionMethod::Stored,
    );
    fs::write(root.path().join("mixed.jar"), multi).unwrap();
    let results = analyze(root.path(), Profile::Moderate, DICTIONARY.as_bytes(), false);
    assert_eq!(results.findings.len(), 1);
    assert_eq!(results.findings[0].name, "client.json");
    assert!(
        results.findings[0]
            .evidence
            .iter()
            .all(|e| e.confidence == Confidence::Low)
    );
    assert!(
        !serde_json::to_string(&results.findings)
            .unwrap()
            .contains("private")
    );
}

#[test]
fn module_index_accepts_ten_thousand_distinct_entries_and_rejects_alias_collision() {
    let mut value: Value = serde_json::from_str(DICTIONARY).unwrap();
    value["module_detection"]["entries"] = Value::Array(
        (0..10_000)
            .map(|n| {
                json!({
                    "id": format!("module-fixture{n}"), "name": format!("Fixture{n}"),
                    "categories": ["misc"], "distinctive": true, "enabled": true,
                    "sources": ["https://example.invalid/synthetic"]
                })
            })
            .collect(),
    );
    let serialized = value.to_string();
    let dictionary = Dictionary::parse(serialized.as_bytes()).unwrap();
    assert_eq!(dictionary.modules.len(), 10_000);
    assert!(dictionary.modules.label_match("fixture 9999").is_some());
    value["module_detection"]["entries"][1]["aliases"] = json!(["fixture 0"]);
    assert!(Dictionary::parse(value.to_string().as_bytes()).is_err());
}
