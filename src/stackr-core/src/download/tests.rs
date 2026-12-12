use super::*;
use crate::github::sha256_hex;
use crate::source::InstallCache;
use tempfile::tempdir;

fn test_cache(root: &Path) -> Cache {
    Cache::new(CacheConfig {
        root: root.to_path_buf(),
        max_blob_bytes: Some(1024 * 1024),
    })
}

#[test]
fn basename_from_url() {
    let url =
        url::Url::parse("https://downloads.example/Cursor-3.32.24-x86_64.AppImage?x=1").unwrap();
    assert_eq!(
        final_basename(&url).unwrap(),
        "Cursor-3.32.24-x86_64.AppImage"
    );
}

#[test]
fn basename_file_is_never_trusted_as_a_cache_hit() {
    let t = tempdir().unwrap();
    let app = t.path().join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("tool"), b"attacker-controlled").unwrap();
    let cache = test_cache(&t.path().join("cache"));
    let artifact = cache
        .fetch_with("url:test", None, false, |out| {
            out.write_all(b"trusted").at("test download")?;
            Ok("tool".into())
        })
        .unwrap();
    let got = materialize(&app, &artifact).unwrap();
    assert_eq!(fs::read(got).unwrap(), b"trusted");
}

#[test]
fn force_redownloads() {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/pkg.AppImage"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"new-bytes"))
            .mount(&server)
            .await;

        let t = tempdir().unwrap();
        let app = t.path().join("app");
        let cache = test_cache(&t.path().join("cache"));
        let url = format!("{}/pkg.AppImage", server.uri());
        let first = ensure_cached_in(&cache, &app, &url, true, None).unwrap();
        assert_eq!(fs::read(&first).unwrap(), b"new-bytes");
        fs::write(&first, b"stale").unwrap();
        let second = ensure_cached_in(&cache, &app, &url, true, None).unwrap();
        assert_eq!(fs::read(&second).unwrap(), b"new-bytes");
    });
}

#[test]
fn tampered_cas_blob_is_refused_before_reuse() {
    let t = tempdir().unwrap();
    let cache = Cache::new(CacheConfig {
        root: t.path().join("cache"),
        max_blob_bytes: Some(1024),
    });
    let artifact = cache
        .fetch_with("url:https://example.invalid/tool", None, false, |out| {
            out.write_all(b"trusted").at("test download")?;
            Ok("tool".into())
        })
        .unwrap();
    fs::write(&artifact.path, b"poison!").unwrap();

    let err = cache
        .fetch_with("url:https://example.invalid/tool", None, false, |_| {
            panic!("tampered cache entries must not fall through to the network")
        })
        .unwrap_err();
    assert!(err.to_string().contains("cache blob was tampered"), "{err}");
}

#[test]
fn checksum_controls_shared_cache_admission() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let body = b"trusted";
    let expected = Checksum {
        algo: Algo::Sha256,
        hex: sha256_hex(body),
    };
    let shared = cache
        .fetch_with("url:shared", Some(&expected), false, |out| {
            out.write_all(body).at("test download")?;
            Ok("shared.bin".into())
        })
        .unwrap();
    let local = cache
        .fetch_with("url:local", None, false, |out| {
            out.write_all(body).at("test download")?;
            Ok("local.bin".into())
        })
        .unwrap();
    assert!(shared.shared);
    assert!(shared.path.starts_with(t.path().join("shared/blobs")));
    assert!(!local.shared);
    assert!(local.path.starts_with(t.path().join("blobs")));
}

#[test]
fn cache_files_are_private() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let artifact = cache
        .fetch_with("url:private", None, false, |out| {
            out.write_all(b"x").at("test download")?;
            Ok("x.bin".into())
        })
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&artifact.path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let index = index_path(t.path(), "url:private", &HostAbi::current()).unwrap();
        assert_eq!(
            fs::metadata(index).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn read_only_shared_cache_hit_needs_no_write_or_network() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let body = b"shared";
    let expected = Checksum {
        algo: Algo::Sha256,
        hex: sha256_hex(body),
    };
    let first = cache
        .fetch_with("url:ro", Some(&expected), false, |out| {
            out.write_all(body).at("test download")?;
            Ok("shared.bin".into())
        })
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(t.path().join("shared"), fs::Permissions::from_mode(0o555)).unwrap();
    }
    let hit = cache
        .fetch_with("url:ro", Some(&expected), false, |_| {
            panic!("read-only cache hit must not use the network")
        })
        .unwrap();
    assert_eq!(hit.path, first.path);
    let missing = Checksum {
        algo: Algo::Sha256,
        hex: "0".repeat(64),
    };
    let err = cache
        .fetch_with("url:ro-miss", Some(&missing), false, |_| {
            Err(Error::Network("offline".into()))
        })
        .unwrap_err();
    assert_eq!(err.to_string(), "network error: offline");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(t.path().join("shared"), fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn offline_cache_miss_returns_network_error_cleanly() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let expected = Checksum {
        algo: Algo::Sha256,
        hex: "0".repeat(64),
    };
    let err = cache
        .fetch_with("url:missing", Some(&expected), false, |_| {
            Err(Error::Network("offline".into()))
        })
        .unwrap_err();
    assert_eq!(err.to_string(), "network error: offline");
}

#[test]
fn blob_size_cap_is_enforced_while_streaming() {
    let t = tempdir().unwrap();
    let cache = Cache::new(CacheConfig {
        root: t.path().to_path_buf(),
        max_blob_bytes: Some(4),
    });
    let err = cache
        .fetch_with("url:large", None, false, |out| {
            out.write_all(b"12345").at("test download")?;
            Ok("large.bin".into())
        })
        .unwrap_err();
    assert!(err.to_string().contains("size cap of 4 bytes"), "{err}");
}

#[test]
fn cache_root_precedence_is_env_then_xdg_then_home() {
    assert_eq!(
        resolve_cache_root(
            Some(std::ffi::OsStr::new("/override")),
            Some(Path::new("/xdg")),
            Some(Path::new("/home/u"))
        ),
        Path::new("/override")
    );
    assert_eq!(
        resolve_cache_root(None, Some(Path::new("/xdg")), Some(Path::new("/home/u"))),
        Path::new("/xdg/stackr")
    );
    assert_eq!(
        resolve_cache_root(None, None, Some(Path::new("/home/u"))),
        Path::new("/home/u/.cache/stackr")
    );
}

#[test]
fn public_http_and_https_downgrades_are_refused() {
    assert!(validate_download_url("http://example.com/tool").is_err());
    assert!(validate_download_url("http://127.0.0.1/tool").is_ok());
    assert!(validate_download_url("https://example.com/tool").is_ok());
}

#[test]
fn package_manager_adapters_use_cache_mirrors() {
    let t = tempdir().unwrap();
    let config = CacheConfig {
        root: t.path().join("cache"),
        max_blob_bytes: Some(1024),
    };

    let npm = install_cache_env_in(&config, InstallCache::Npm).unwrap();
    assert_eq!(
        npm,
        vec![(
            "npm_config_cache".into(),
            config
                .root
                .join("mirrors/npm")
                .to_string_lossy()
                .into_owned()
        )]
    );

    let cargo = install_cache_env_in(&config, InstallCache::Cargo).unwrap();
    assert!(cargo.iter().any(|(key, value)| {
        key == "CARGO_HOME" && Path::new(value) == config.root.join("mirrors/cargo")
    }));
    assert!(cargo.iter().any(|(key, _)| key == "CARGO_INSTALL_ROOT"));

    let nix = install_cache_env_in(&config, InstallCache::Nix).unwrap();
    assert!(nix.is_empty());
    let notes = fs::read_to_string(config.root.join("mirrors/nix/README")).unwrap();
    assert!(notes.contains("nix copy --to file://"));

    fs::write(
        config.root.join("mirrors/nix/nix-cache-info"),
        "StoreDir: /nix/store\n",
    )
    .unwrap();
    let nix = install_cache_env_in(&config, InstallCache::Nix).unwrap();
    assert!(nix.iter().any(|(key, value)| {
        key == "NIX_CONFIG"
            && value.contains("extra-substituters = file://")
            && value.contains("/mirrors/nix")
    }));
}

#[test]
fn status_verify_and_prune_cover_cas_files() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    cache
        .fetch_with("url:kept", None, false, |out| {
            out.write_all(b"kept").at("test download")?;
            Ok("kept.bin".into())
        })
        .unwrap();

    let orphan_digest = sha256_hex(b"orphan");
    let orphan = blob_path(t.path(), &orphan_digest).unwrap();
    fs::create_dir_all(orphan.parent().unwrap()).unwrap();
    fs::write(&orphan, b"orphan").unwrap();

    let status = cache.status().unwrap();
    assert_eq!(status.blobs, 2);
    assert_eq!(status.indexes, 1);
    assert_eq!(status.blob_bytes, 10);

    let verified = cache.verify().unwrap();
    assert!(verified.errors.is_empty(), "{:?}", verified.errors);
    assert_eq!(verified.blobs, 2);
    assert_eq!(verified.indexes, 1);

    let preview = cache.prune(true).unwrap();
    assert_eq!(preview.removed_blobs, 1);
    assert!(orphan.exists());
    let pruned = cache.prune(false).unwrap();
    assert_eq!(pruned.removed_blobs, 1);
    assert_eq!(pruned.removed_bytes, 6);
    assert!(!orphan.exists());
}

#[test]
fn verify_reports_tampered_blob_without_deleting_it() {
    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let artifact = cache
        .fetch_with("url:tampered", None, false, |out| {
            out.write_all(b"trusted").at("test download")?;
            Ok("tool".into())
        })
        .unwrap();
    fs::write(&artifact.path, b"changed").unwrap();

    let report = cache.verify().unwrap();
    assert_eq!(report.errors.len(), 2);
    assert!(report.errors.iter().any(|error| error.contains("tampered")));
    assert!(artifact.path.exists());
}

#[cfg(unix)]
#[test]
fn verify_refuses_symlinks_inside_cas_roots() {
    use std::os::unix::fs::symlink;

    let t = tempdir().unwrap();
    let cache = test_cache(t.path());
    let blobs = t.path().join("blobs/sha256/aa");
    fs::create_dir_all(&blobs).unwrap();
    let outside = t.path().join("outside");
    fs::write(&outside, b"outside").unwrap();
    symlink(&outside, blobs.join("a".repeat(64))).unwrap();

    let error = cache.verify().unwrap_err();
    assert!(error.to_string().contains("not a regular file"), "{error}");
    assert_eq!(fs::read(outside).unwrap(), b"outside");
}
