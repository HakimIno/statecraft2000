use persistence::{load, save};
use std::fs;

#[test]
fn rejects_truncation_wrong_version_and_payload_damage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.sc2k");
    save(&path, &42_u64).unwrap();
    let original = fs::read(&path).unwrap();
    for len in 0..original.len() {
        fs::write(&path, &original[..len]).unwrap();
        assert!(load::<u64>(&path).is_err());
    }
    for i in 0..original.len() {
        let mut altered = original.clone();
        altered[i] ^= 1;
        fs::write(&path, altered).unwrap();
        assert!(load::<u64>(&path).is_err());
    }
}

#[test]
fn failed_writes_preserve_existing_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.sc2k");
    save(&path, &1_u64).unwrap();
    save(&path, &2_u64).unwrap();
    let bad_keys = std::collections::BTreeMap::from([((1, 2), 3)]);
    assert!(save(&path, &bad_keys).is_err());
    assert_eq!(load::<u64>(&path).unwrap(), 2);
    fs::write(&path, b"scenario content").unwrap();
    assert!(save(&path, &3_u64).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"scenario content");
}
