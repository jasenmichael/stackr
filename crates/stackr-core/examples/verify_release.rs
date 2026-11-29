//! Release-time check (run by scripts/sign-release.sh): verify SHA256SUMS.minisig with
//! the same code and rules as `stackr update stackr`, so CI can't publish a signature
//! (legacy, wrong key, wrong trusted comment) that every client would refuse.
//!
//!   cargo run -q -p stackr-core --example verify_release -- <minisign.pub> <SHA256SUMS> <SHA256SUMS.minisig> <tag>

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [pubkey, sums, sig, tag] = args.as_slice() else {
        eprintln!("usage: verify_release <minisign.pub> <SHA256SUMS> <SHA256SUMS.minisig> <tag>");
        return ExitCode::from(2);
    };
    let read = |p: &str| std::fs::read(p).map_err(|e| format!("{p}: {e}"));
    let res = (|| -> Result<(), String> {
        let text = String::from_utf8(read(pubkey)?).map_err(|_| format!("{pubkey}: not text"))?;
        let key = stackr_core::selfupdate::parse_public_key(&text).map_err(|e| e.to_string())?;
        stackr_core::selfupdate::check_signature(&key, &read(sums)?, &read(sig)?, tag)
    })();
    match res {
        Ok(()) => {
            println!("verify_release: {sums} signature ok for {tag}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("verify_release: error: {e}");
            ExitCode::FAILURE
        }
    }
}
