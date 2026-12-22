//! Actual image-owner file retention; no interpreter/upgrade acceptance claim.
#![cfg(test)]

use super::*;

#[tokio::test]
async fn retained_packaged_original_survives_owner_and_source_replacement() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("installed-worker");
    let archive = root.path().join("native-originals");
    std::fs::write(&source, b"original packaged executable bytes").unwrap();
    let old = PackagedExecutableImage::capture(&source, 128)
        .await
        .unwrap();
    let original = old.checksum();
    old.retain_at(&archive, 128).await.unwrap();
    let temporary = old.path();
    drop(old);
    assert!(!temporary.exists());

    std::fs::write(&source, b"successor packaged executable bytes").unwrap();
    let current = PackagedExecutableImage::capture(&source, 128)
        .await
        .unwrap();
    assert_ne!(current.checksum(), original);
    current.retain_at(&archive, 128).await.unwrap();
    std::fs::remove_file(&source).unwrap();
    let restored = current.restore_original(original, 128).await.unwrap();
    assert_eq!(restored.checksum(), original);
    assert_eq!(
        std::fs::read(restored.path()).unwrap(),
        b"original packaged executable bytes"
    );
    assert_eq!(
        std::fs::read(current.path()).unwrap(),
        b"successor packaged executable bytes"
    );
    assert!(matches!(
        current.restore_original(original, 1).await,
        Err(NativeImageError::Capacity)
    ));
    assert!(matches!(
        current.restore_original([9; 32], 128).await,
        Err(NativeImageError::Storage)
    ));
}

#[tokio::test]
async fn retained_packaged_collision_or_corruption_is_never_replaced_or_substituted() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let archive = root.path().join("native-originals");
    std::fs::write(&source, b"original bytes").unwrap();
    let old = PackagedExecutableImage::capture(&source, 128)
        .await
        .unwrap();
    old.retain_at(&archive, 128).await.unwrap();
    old.retain_at(&archive, 128).await.unwrap();
    let original = old.checksum();
    let path = archive.join(hex::encode(original));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    std::fs::write(&path, b"corrupt retained bytes").unwrap();
    assert_eq!(
        old.retain_at(&archive, 128).await,
        Err(NativeImageError::Integrity)
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"corrupt retained bytes");
    std::fs::write(&source, b"different current bytes").unwrap();
    let current = PackagedExecutableImage::capture(&source, 128)
        .await
        .unwrap();
    current.retain_at(&archive, 128).await.unwrap();
    assert!(matches!(
        current.restore_original(original, 128).await,
        Err(NativeImageError::Integrity)
    ));
    assert_eq!(
        std::fs::read(current.path()).unwrap(),
        b"different current bytes"
    );
}

#[tokio::test]
async fn packaged_retention_refuses_invalid_capacity_and_an_unbound_original() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    std::fs::write(&source, b"current bytes").unwrap();
    let image = PackagedExecutableImage::capture(&source, 128)
        .await
        .unwrap();
    let archive = root.path().join("native-originals");
    for max_bytes in [0, 1, u64::MAX] {
        assert_eq!(
            image.retain_at(&archive, max_bytes).await,
            Err(NativeImageError::Capacity)
        );
    }
    assert!(matches!(
        image.restore_original([1; 32], 128).await,
        Err(NativeImageError::Identity)
    ));
    image.retain_at(&archive, 128).await.unwrap();
    assert_eq!(
        image
            .retain_at(&root.path().join("another-archive"), 128)
            .await,
        Err(NativeImageError::Identity)
    );
    assert!(!root.path().join("another-archive").exists());
    assert_eq!(std::fs::read(image.path()).unwrap(), b"current bytes");
}
