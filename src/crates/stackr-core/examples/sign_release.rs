//! Release-time signing (run by scripts/sign-release.sh in the release workflow): sign
//! SHA256SUMS with the stackr release key, in pure Rust, so the runner needs no `minisign`
//! package. The key and password come from the environment, never from argv:
//!
//!   STACKR_SIGNING_KEY="$(cat stackr-signing.key)" [STACKR_SIGNING_PASSWORD=...] \
//!     cargo run -q --locked -p stackr-core --example sign_release -- <SHA256SUMS> <out.minisig> <tag>
//!
//! The signature is prehashed (what `minisign -S` writes) with the trusted comment
//! `stackr-release <tag>`, which is what `stackr update stackr` and install.sh require.
//! scripts/sign-release.sh then checks it with the `verify_release` example.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sums, out, tag] = args.as_slice() else {
        eprintln!(
            "usage: sign_release <SHA256SUMS> <out.minisig> <tag>  (key in STACKR_SIGNING_KEY)"
        );
        return ExitCode::from(2);
    };
    let key = std::env::var("STACKR_SIGNING_KEY").unwrap_or_default();
    let password = std::env::var("STACKR_SIGNING_PASSWORD").unwrap_or_default();
    let res = std::fs::read(sums)
        .map_err(|e| format!("{sums}: {e}"))
        .and_then(|data| sign(&key, &password, &data, tag))
        .and_then(|sig| std::fs::write(out, sig).map_err(|e| format!("{out}: {e}")));
    match res {
        Ok(()) => {
            println!("sign_release: wrote {out} for {tag}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("sign_release: error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Sign `data` with the minisign secret key file text `key` (encrypted with `password`, or
/// unencrypted when `password` is empty). Errors never include the key or password.
fn sign(key: &str, password: &str, data: &[u8], tag: &str) -> Result<String, String> {
    if key.trim().is_empty() {
        return Err("STACKR_SIGNING_KEY is empty (see docs/release.md)".into());
    }
    let sk_box = minisign::SecretKeyBox::from_string(key.trim())
        .map_err(|_| "STACKR_SIGNING_KEY is not a minisign secret key file".to_string())?;
    // An empty password means an unencrypted key (`minisign -G -W`). Passing None to the
    // encrypted path would make the crate prompt on a terminal, which CI doesn't have.
    let sk = if password.is_empty() {
        sk_box
            .into_unencrypted_secret_key()
            .map_err(|_| "the key is encrypted but STACKR_SIGNING_PASSWORD is empty".to_string())?
    } else {
        sk_box
            .into_secret_key(Some(password.to_string()))
            .map_err(|_| {
                "could not decrypt STACKR_SIGNING_KEY: wrong STACKR_SIGNING_PASSWORD?".to_string()
            })?
    };
    let comment = stackr_core::selfupdate::trusted_comment(tag);
    let sig = minisign::sign(
        None,
        &sk,
        std::io::Cursor::new(data),
        Some(&comment),
        Some("signature from the stackr release key"),
    )
    .map_err(|e| format!("signing failed: {e}"))?;
    Ok(sig.into_string())
}

#[cfg(test)]
mod tests {
    use super::sign;
    use stackr_core::selfupdate::{check_signature, parse_public_key};

    fn pubkey(kp: &minisign::KeyPair) -> minisign_verify::PublicKey {
        parse_public_key(&kp.pk.to_box().unwrap().into_string()).unwrap()
    }

    #[test]
    fn encrypted_key_signs_what_clients_accept() {
        let kp = minisign::KeyPair::generate_encrypted_keypair(Some("pw".into())).unwrap();
        let key = kp.sk.to_box(None).unwrap().into_string();
        let data = b"abc  stackr-cli-x86_64-unknown-linux-musl.tar.gz\n";
        let sig = sign(&key, "pw", data, "v1.2.3").unwrap();
        check_signature(&pubkey(&kp), data, sig.as_bytes(), "v1.2.3").unwrap();
        // Bound to the tag, and to the data.
        assert!(check_signature(&pubkey(&kp), data, sig.as_bytes(), "v1.2.4").is_err());
        assert!(check_signature(&pubkey(&kp), b"other", sig.as_bytes(), "v1.2.3").is_err());
    }

    #[test]
    fn wrong_or_missing_password_is_an_error_without_secrets() {
        let kp = minisign::KeyPair::generate_encrypted_keypair(Some("pw".into())).unwrap();
        let key = kp.sk.to_box(None).unwrap().into_string();
        let e = sign(&key, "nope", b"x", "v1.0.0").unwrap_err();
        assert!(e.contains("wrong STACKR_SIGNING_PASSWORD"), "{e}");
        assert!(!e.contains("nope") && !e.contains(key.lines().nth(1).unwrap()));
        let e = sign(&key, "", b"x", "v1.0.0").unwrap_err();
        assert!(e.contains("PASSWORD is empty"), "{e}");
        assert!(
            sign("", "pw", b"x", "v1.0.0")
                .unwrap_err()
                .contains("empty")
        );
    }

    #[test]
    fn unencrypted_key_signs_with_an_empty_password() {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let key = kp.sk.to_box(None).unwrap().into_string();
        let sig = sign(&key, "", b"data", "v0.1.2").unwrap();
        check_signature(&pubkey(&kp), b"data", sig.as_bytes(), "v0.1.2").unwrap();
    }
}
