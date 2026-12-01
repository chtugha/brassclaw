//! Exact reviewed archive identities shared by build-time bundling and runtime verification.

pub(crate) const PG_VERSION: &str = "16.4.0";
pub(crate) const PGVECTOR_VERSION: &str = "0.8.0";

pub(crate) fn expected_pg_sha256(target: &str) -> Option<&'static str> {
    match target {
        // Linux amd64 — glibc
        // Source: postgresql-16.4.0-x86_64-unknown-linux-gnu.tar.gz.sha256
        "x86_64-unknown-linux-gnu" => {
            Some("1059350056c24e6dd3974af7582199c2a4d06078ecb2beb9f4b26b6debea6d37")
        }
        // Linux amd64 — musl
        // Source: postgresql-16.4.0-x86_64-unknown-linux-musl.tar.gz.sha256
        "x86_64-unknown-linux-musl" => {
            Some("7cc4ba47dd1ceb61876b59094ed7e09bf118e903ef23dbc8ff453f4a3d782f17")
        }
        // Linux arm64 — glibc
        // Source: postgresql-16.4.0-aarch64-unknown-linux-gnu.tar.gz.sha256
        "aarch64-unknown-linux-gnu" => {
            Some("62736e25b44c92ca8621987df9a8940ccbad158ad30dcbda105b4587fa5db2b3")
        }
        // Linux arm64 — musl
        // Source: postgresql-16.4.0-aarch64-unknown-linux-musl.tar.gz.sha256
        "aarch64-unknown-linux-musl" => {
            Some("9013ef13b7677693ecf69cf09d6e4e64789809b910c02517deb118e995cac2e1")
        }
        // macOS Apple Silicon (arm64)
        // Source: postgresql-16.4.0-aarch64-apple-darwin.tar.gz.sha256
        "aarch64-apple-darwin" => {
            Some("0ec91e77eff381e43e3963f012aff3acb9de12ad3739a625e57cce9671b28b0f")
        }
        // macOS Intel (x86_64)
        // Source: postgresql-16.4.0-x86_64-apple-darwin.tar.gz.sha256
        "x86_64-apple-darwin" => {
            Some("3193b9747c610139990c9913ff5fd5ad73cd38cefcd5ffcdc46079fd1479406e")
        }
        // Windows amd64
        // Source: postgresql-16.4.0-x86_64-pc-windows-msvc.tar.gz.sha256
        "x86_64-pc-windows-msvc" => {
            Some("e01be1f09d72f989f998845765786c779f78128eae0edb99380285838d34c447")
        }
        _ => None,
    }
}
