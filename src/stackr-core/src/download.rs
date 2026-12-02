//! Per-app download cache: store assets next to the app markdown file.
//!
//! Resolve a URL (follow redirects), take the final basename, and if that file
//! already exists in the app dir reuse it; otherwise download there. Used by
//! `stackr download` from install/update recipes (does not take the stackr lock).

use crate::error::{Error, IoContext, Result};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use ureq::ResponseExt;

/// Ensure `url` is cached as a file beside the app config (`app_dir/<basename>`).
///
/// When `force` is false and that file already exists and is non-empty, skip the
/// download. A pin/version change that resolves to a new basename downloads a
/// new file; the next install finds it and skips.
pub fn ensure_cached(app_dir: &Path, url: &str, force: bool) -> Result<PathBuf> {
    if url.is_empty() {
        return Err(Error::Other("download url is empty".into()));
    }
    fs::create_dir_all(app_dir).at(app_dir)?;
    // Channel URLs end in `latest` / `3.32` (no dot). Direct asset URLs already
    // name the file — reuse without hitting the network when present.
    if !force
        && let Ok(hint) = final_basename(url)
        && hint.contains('.')
    {
        let dest = app_dir.join(&hint);
        if dest.is_file() {
            let meta = fs::metadata(&dest).at(&dest)?;
            if meta.len() > 0 {
                return Ok(dest);
            }
        }
    }
    let final_url = resolve_final_url(url)?;
    let name = final_basename(&final_url)?;
    let dest = app_dir.join(&name);
    if !force && dest.is_file() {
        let meta = fs::metadata(&dest).at(&dest)?;
        if meta.len() > 0 {
            return Ok(dest);
        }
    }
    download_to(&final_url, &dest)?;
    Ok(dest)
}

fn final_basename(url: &str) -> Result<String> {
    let path = url.split('?').next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("").trim().to_string();
    if name.is_empty() || name == "." || name == ".." || name.contains('\0') {
        return Err(Error::Other(format!(
            "could not derive a file name from download url '{url}'"
        )));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(Error::Other(format!("unsafe download file name '{name}'")));
    }
    Ok(name)
}

fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(10)
        .build();
    ureq::Agent::new_with_config(config)
}

fn resolve_final_url(url: &str) -> Result<String> {
    let agent = agent();
    // HEAD first so large AppImage/.deb bodies are not fetched just for the name.
    if let Ok(resp) = agent.head(url).call() {
        let code = resp.status().as_u16();
        if (200..400).contains(&code) {
            let final_url = resp.get_uri().to_string();
            if !final_url.is_empty() && final_url != url {
                return Ok(final_url);
            }
            if (200..300).contains(&code) {
                return Ok(if final_url.is_empty() {
                    url.to_string()
                } else {
                    final_url
                });
            }
        }
    }
    let resp = agent
        .get(url)
        .header("Range", "bytes=0-0")
        .call()
        .map_err(|e| Error::Other(format!("resolve {url}: {e}")))?;
    let code = resp.status().as_u16();
    if !(200..400).contains(&code) {
        return Err(Error::Other(format!("resolve {url}: HTTP {code}")));
    }
    let final_url = resp.get_uri().to_string();
    if final_url.is_empty() {
        Ok(url.to_string())
    } else {
        Ok(final_url)
    }
}

fn download_to(url: &str, dest: &Path) -> Result<()> {
    let partial = dest.with_file_name(format!(
        "{}.partial.{}",
        dest.file_name().and_then(|f| f.to_str()).unwrap_or("asset"),
        std::process::id()
    ));
    let agent = ureq::Agent::config_builder().max_redirects(10).build();
    let agent = ureq::Agent::new_with_config(agent);
    let mut resp = agent
        .get(url)
        .call()
        .map_err(|e| Error::Other(format!("download {url}: {e}")))?;
    let mut file = fs::File::create(&partial).at(&partial)?;
    let mut body = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = body
            .read(&mut buf)
            .map_err(|e| Error::Other(format!("download {url}: {e}")))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).at(&partial)?;
    }
    drop(file);
    fs::rename(&partial, dest).at(dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn basename_from_url() {
        assert_eq!(
            final_basename("https://downloads.example/Cursor-3.32.24-x86_64.AppImage?x=1").unwrap(),
            "Cursor-3.32.24-x86_64.AppImage"
        );
    }

    #[test]
    fn skips_existing_file_without_network() {
        let t = tempdir().unwrap();
        let f = t.path().join("Cursor-1.AppImage");
        fs::write(&f, b"cached").unwrap();
        let got =
            ensure_cached(t.path(), "https://example.invalid/Cursor-1.AppImage", false).unwrap();
        assert_eq!(got, f);
        assert_eq!(fs::read(&f).unwrap(), b"cached");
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
            Mock::given(method("HEAD"))
                .and(path("/pkg.AppImage"))
                .respond_with(ResponseTemplate::new(200))
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .and(path("/pkg.AppImage"))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(b"new-bytes"))
                .mount(&server)
                .await;

            let t = tempdir().unwrap();
            let url = format!("{}/pkg.AppImage", server.uri());
            let first = ensure_cached(t.path(), &url, true).unwrap();
            assert_eq!(fs::read(&first).unwrap(), b"new-bytes");
            fs::write(&first, b"stale").unwrap();
            let second = ensure_cached(t.path(), &url, true).unwrap();
            assert_eq!(fs::read(&second).unwrap(), b"new-bytes");
        });
    }
}
