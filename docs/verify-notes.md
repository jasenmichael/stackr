# [verify] notes

What I checked for each SPEC.md item marked **[verify]**, plus other external facts the
code relies on. Checked 2026-11-28 against crates.io, npm, GitHub and the projects' own sources.

## Crates (§10.3)

| Crate | Version used | Status / note |
|---|---|---|
| `serde_yaml` | — | **Archived** (last release 2024-03), not used. |
| `serde-saphyr` | 2.2.0 | **Chosen YAML deserializer.** Actively maintained (release 2026-11-18), panic-free, no `unsafe`, fuzzed, runs the YAML test suite. Deserializes straight into Rust types. Gotchas found: in untagged/buffered contexts YAML 1.1 booleans (`y`, `n`, `yes`, `on`) parse as bools, and `BinSpec` needed a hand-written visitor inside the internally tagged `source` enum. |
| `serde_yaml_ng` 0.10 / `serde_norway` 0.9 | — | Forks of serde_yaml, last releases 2024. Considered, not chosen. |
| `serde_yml` 0.0.13 | — | Not chosen: pre-1.0, and the community has raised soundness and maintenance concerns. |
| `clap` 4.6, `schemars` 1.2, `semver` 1.0, `regex` 1.13, `which` 8.0, `include_dir` 0.7.4, `dirs` 7.0, `similar` 3.2, `strsim` 0.11, `comfy-table` 8.0, `termimad` 0.35, `inquire` 0.9.5, `chrono` 0.4, `thiserror` 2, `anyhow` 1 | as listed | All maintained, with releases in 2026 (include_dir 2024 and strsim 2024 are stable and widely used). |
| `reqwest` + `tokio` | — | Replaced by `ureq` 3.5 (rustls + webpki-roots, blocking). See decisions.md. |
| `fs4` / `fd-lock` | — | Not needed: `std::fs::File::try_lock` is stable since Rust 1.89 (MSRV 1.89). |
| `self_update` 1.3 / `self-replace` 1.5 | self-replace 1.5.1 | **self-replace** does the atomic swap of the running binary. Download, checksum and extract reuse stackr's own github-release code (and its mocked client), so `self_update`'s separate HTTP stack isn't pulled in. |
| `wiremock` 0.6.5, `assert_cmd` 2.2, `tempfile` 3.27 | as listed | Tests only. |

## Distribution (§10.5)

- **dist (formerly cargo-dist):** maintained. v0.34.0 was released 2026-11-02 and the repo isn't
  archived. `dist init`/`dist generate` produced `dist-workspace.toml` and
  `.github/workflows/release.yml` with dist 0.34.0, built from crates.io into a scratch dir.
  `dist plan` lists `stackr-cli-<target>.tar.gz` + `.sha256` for the four targets, plus
  `stackr-cli-installer.sh`, an npm package and `sha256.sum`.
- **Names:** `stackr` is **taken** on crates.io (an unrelated crate, v0.1.10) and on npm (an
  unrelated package). `@stackr/cli` is also **taken** on npm. `stackr-core`, `stackr-cli`
  (crates.io) and `stackr-cli` (npm) were **free**. Chosen: crates `stackr-core` + `stackr-cli`
  (binary `stackr`), npm `stackr-cli`.
- **TLS for static musl builds:** `ureq` → `rustls` + `ring` + bundled `webpki-roots`, with no
  OpenSSL dependency.

## Core apps (§4.5, §10.6)

- **Devbox install script** (`get.jetify.com/devbox`, read 2026-11-28): it hard-codes
  `INSTALL_DIR="/usr/local/bin"`, moves the binary there with `$(command -v sudo) bash -c "mv …"`,
  and asks for confirmation on `/dev/tty` unless `FORCE=1`. That's why the core app uses the
  **`github-release` source** instead (assets `devbox_<v>_{linux,darwin}_{amd64,arm64}.tar.gz` +
  `checksums.txt`). I downloaded and listed v0.23.0's linux_amd64 tarball, without executing
  anything: it contains a single `devbox` binary at the root, and its sha256 matches `checksums.txt`.
- **Devbox → Nix:** `devbox setup nix` (hidden subcommand in `internal/boxcli/setup.go`) calls the
  Nix installer directly. `EnsureNixInstalled` only waits for Enter when stdout is a TTY. stackr
  pipes stdout, so it doesn't prompt. As root, Devbox picks multi-user mode. That's how I answered
  the spec's "which command reliably triggers it".
- **Nix needs sudo** to create `/nix`. `sudo: true` is set on the `nix` app (owner-approved);
  non-interactive runs preflight `sudo -n true`.
- **Nix uninstall paths:** single-user removal follows the Nix manual's uninstall page
  (`~/.nix-profile`, `~/.nix-defexpr`, `~/.nix-channels`, `~/.local/state/nix`, `~/.cache/nix`,
  `/nix`). **Not executed.**
- **Devbox data dirs** for `purge` (`~/.cache/devbox`, `~/.local/share/devbox`): from the spec,
  **not confirmed** against Devbox's source.
- **fnm installer** (`fnm.vercel.app/install`): supports `--install-dir`, needs `unzip`, and
  appends an `FNM_PATH` + `fnm env` block to the shell rc. `fnm default <version>` is a
  documented command.
- **npm registry:** `GET /@scope/pkg/latest` works unencoded (HTTP 200, checked for
  `@anthropic-ai/claude-code`).
- **crates.io API** needs a User-Agent; `crate.max_stable_version` is the field used.

## Later phases (§13), not built

- Tailwind Play CDN, shadcn alternatives, gpui status: not investigated (M5+ is out of scope).
