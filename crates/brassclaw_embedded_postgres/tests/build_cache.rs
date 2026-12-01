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
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input));
    pgvector_cache::record(&archive, &receipt, &input).unwrap();
    assert!(pgvector_cache::is_current(&archive, &receipt, &input));
    let successor =
        pgvector_cache::fingerprint(&[b"new PG archive", b"source", b"target", b"compiler"]);
    assert!(!pgvector_cache::is_current(&archive, &receipt, &successor));
    std::fs::write(&archive, b"corrupt cached extension").unwrap();
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input));
    std::fs::remove_file(&archive).unwrap();
    assert!(!pgvector_cache::is_current(&archive, &receipt, &input));
    // Adjacent fields cannot alias because of concatenation ambiguity.
    assert_ne!(
        pgvector_cache::fingerprint(&[b"ab", b"c"]),
        pgvector_cache::fingerprint(&[b"a", b"bc"])
    );
}
