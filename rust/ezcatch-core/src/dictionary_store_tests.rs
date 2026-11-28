use super::*;

const DICTIONARY: &str = include_str!("../../../dictionary/dictionary.json");

#[test]
fn no_dictionary_is_reported_even_with_legacy_channel_files() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(root.path().join("dictionary-channel.json"), "{}").unwrap();
    fs::write(data.join("dictionary.official.json"), "{}").unwrap();
    let (status, selected) = Store::new(root.path().to_owned(), data).status();
    assert!(selected.is_none());
    assert!(status.active.is_none());
    assert!(status.warnings.is_empty());
}

#[test]
fn import_is_atomic_and_does_not_replace_good_copy_with_invalid_data() {
    let root = tempfile::tempdir().unwrap();
    let portable = root.path().join("dictionary.json");
    fs::write(&portable, DICTIONARY).unwrap();
    let store = Store::new(root.path().to_owned(), root.path().join("data"));
    assert_eq!(store.status().1.unwrap().info.origin, "portátil");
    let invalid = root.path().join("invalid.json");
    fs::write(&invalid, "{").unwrap();
    store.import(&portable).unwrap();
    assert!(store.import(&invalid).is_err());
    assert_eq!(store.status().1.unwrap().info.origin, "importado");
    store.clear_import().unwrap();
    assert_eq!(store.status().1.unwrap().info.origin, "portátil");
}
