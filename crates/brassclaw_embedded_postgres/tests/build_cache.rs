#[path = "../pgvector_cache.rs"]
mod pgvector_cache;

#[test]
fn extension_cache_requires_original_inputs_and_unchanged_finished_bytes() {
    let root = tempfile::tempdir().unwrap();
    let archive = root.path().join("pgvector.tar.gz");
    let receipt = root.path().join("pgvector.receipt");
    let input = pgvector_cache::fingerprint(&[b"PG archive", b"source", b"target", b"compiler"]);
    // This tests the real cache's filesystem contract, not extension loading.
    std::fs::write(&archive, b"unfinished extension").unwrap();
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input).unwrap());
    pgvector_cache::record(&archive, &receipt, &input).unwrap();
    assert!(pgvector_cache::is_current(&archive, &receipt, &input).unwrap());
    let successor =
        pgvector_cache::fingerprint(&[b"new PG archive", b"source", b"target", b"compiler"]);
    assert!(!pgvector_cache::is_current(&archive, &receipt, &successor).unwrap());
    std::fs::write(&archive, b"corrupt cached extension").unwrap();
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input).unwrap());
    std::fs::remove_file(&archive).unwrap();
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input).unwrap());
    // Adjacent fields cannot alias because of concatenation ambiguity.
    assert_ne!(
        pgvector_cache::fingerprint(&[b"ab", b"c"]),
        pgvector_cache::fingerprint(&[b"a", b"bc"])
    );
}

#[test]
fn cache_io_failures_are_errors_instead_of_rebuild_permission() {
    let root = tempfile::tempdir().unwrap();
    let archive = root.path().join("pgvector.tar.gz");
    let receipt = root.path().join("pgvector.receipt");
    std::fs::create_dir(&archive).unwrap();
    assert!(pgvector_cache::is_current(&archive, &receipt, "original").is_err());
    std::fs::remove_dir(&archive).unwrap();
    std::fs::write(&archive, b"complete bytes").unwrap();
    std::fs::create_dir(&receipt).unwrap();
    assert!(pgvector_cache::is_current(&archive, &receipt, "original").is_err());
    std::fs::remove_dir(&receipt).unwrap();
    std::fs::write(&receipt, [0xff]).unwrap();
    assert!(pgvector_cache::is_current(&archive, &receipt, "original").is_err());
}
