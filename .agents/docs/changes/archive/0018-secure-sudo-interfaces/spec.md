# Spec: Secure sudo across all interfaces

- Change: `0018-secure-sudo-interfaces` · Issue: #18 · Type: feat
- Status: Shipped
- Branch: `development`

## Problem

Apps with `sudo: true` must remain installable. CLI and GUI already authenticate safely.
Web UI runs `--yes` without a password channel, so password-sudo users fail.
MCP must not become a remote password pipe.

## Goals

1. Web UI: same handshake as GUI (`STACKR_SUDO_PASSWORD_STDIN` + `sudo needed:` → one password line).
2. Password never logged, stored, or returned in API output.
3. Document CLI / GUI / webui / MCP behavior clearly.
4. MCP stays read-only for tools (no install-with-password).

## Non-goals

- Passwordless sudo requirement for interactive UIs.
- Sending sudo passwords through MCP JSON-RPC.
- Changing which core apps set `sudo: true`.

## Requirements

- **R1** `POST /api/run` accepts optional `sudoPassword` (max 512 chars). Mutating runs spawn with `STACKR_SUDO_PASSWORD_STDIN=1` and feed the password when stderr shows `sudo needed:`.
- **R2** If `sudo needed:` appears and no password was provided, fail with a clear error (no hang).
- **R3** Web UI: after dry-run plan confirm, if `sudo_apps` non-empty, show a password dialog (`type=password`); cancel aborts; password sent only in that POST body over loopback.
- **R4** Scrub password from any captured stdout/stderr before returning to the client.
- **R5** Docs: cli.md, webui.md, desktop.md, agents.md describe each surface.
- **R6** Unit tests: password length reject; scrub; parse `sudo_apps` from plan JSON.

## Impact on SPEC.md

- §13 / packages / UI: webui sudo handshake matches GUI.
- Optional one-liner in §6 or doctor notes if needed.

## Open questions

None — approved by user “go”.
