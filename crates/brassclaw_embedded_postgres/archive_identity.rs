//! Exact reviewed archive identities shared by build-time bundling and runtime verification.

pub(crate) const PGVECTOR_VERSION: &str = "0.8.0";

/// Version and archive digest are selected together. Updating one qualified
/// target must not silently raise another target's OS/runtime requirements.
pub(crate) struct ArchiveIdentity {
    pub(crate) version: &'static str,
    pub(crate) sha256: &'static str,
}

pub(crate) fn for_target(target: &str) -> Option<ArchiveIdentity> {
    let (version, sha256) = match target {
        // Audited 16.16 GNU x86-64 package includes the private libxml ABI
        // closure missing from 16.4. Other targets retain their reviewed pins
        // pending their own native package/upgrade acceptance (subplan 22).
        "x86_64-unknown-linux-gnu" => (
            "16.16.0",
            "f668fbc685cdcb71d6a82f57035bed7d97b059e2d8a1d3adf317ec36c5e861d2",
        ),
        "x86_64-unknown-linux-musl" => (
            "16.4.0",
            "7cc4ba47dd1ceb61876b59094ed7e09bf118e903ef23dbc8ff453f4a3d782f17",
        ),
        "aarch64-unknown-linux-gnu" => (
            "16.4.0",
            "62736e25b44c92ca8621987df9a8940ccbad158ad30dcbda105b4587fa5db2b3",
        ),
        "aarch64-unknown-linux-musl" => (
            "16.4.0",
            "9013ef13b7677693ecf69cf09d6e4e64789809b910c02517deb118e995cac2e1",
        ),
        "aarch64-apple-darwin" => (
            "16.4.0",
            "0ec91e77eff381e43e3963f012aff3acb9de12ad3739a625e57cce9671b28b0f",
        ),
        "x86_64-apple-darwin" => (
            "16.4.0",
            "3193b9747c610139990c9913ff5fd5ad73cd38cefcd5ffcdc46079fd1479406e",
        ),
        "x86_64-pc-windows-msvc" => (
            "16.4.0",
            "e01be1f09d72f989f998845765786c779f78128eae0edb99380285838d34c447",
        ),
        _ => return None,
    };
    Some(ArchiveIdentity { version, sha256 })
}

pub(crate) fn expected_pg_sha256(target: &str) -> Option<&'static str> {
    for_target(target).map(|archive| archive.sha256)
}
