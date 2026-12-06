---
name: local-host-auth
description: >
  Use the gitignored repo-root passwd.file for macOS admin / sudo / Settings
  authorization during System Settings 2 RE and verification. Use when a probe
  needs a password, sudo -S, an authorization sheet, or the user says not to
  ask for credentials again.
---

# Local host auth

## File

Path: `passwd.file` (repo root).

- Gitignored. Mode `600`.
- Line 1+ may be comments (`#…`). **First non-empty, non-comment line** is the password.
- Never `Read` / print / commit / log the password. Pipe only.

## Create if missing

If the file is absent, write a stub (comments only) and open it for the user.
Do not invent a password. Do not ask them to paste it into chat.

## Consume (examples)

```bash
# sudo non-interactive when NOPASSWD unavailable
PASS=$(awk '!/^[[:space:]]*#/ && NF{print; exit}' passwd.file)
printf '%s\n' "$PASS" | sudo -S -p '' <command>
unset PASS
```

Prefer `sudo -n` first. Only fall back to `passwd.file` when `-n` fails and
the command is an authorized RE/verification step on this host.

## Product boundary

`system-settings-core`, helpers, `ss2`, and Slint never read `passwd.file`.
Auth for product paths stays Apple Authorization / entitlements.

## Hard stop — never authorize these

Even with `passwd.file` available, **do not** enter the password to enable or
run host-breaking / high-risk Settings actions, including (non-exhaustive):

- Lockdown Mode (enable)
- Erase All Content and Settings / Transfer or Reset destructive paths
- FileVault disable, Startup Disk bless, Firmware password changes
- Turning off SIP / AMFI, or any “recover Mac” / Activation Lock flows
- Deleting the user’s primary login password or primary Touch ID Finger 1

If Settings shows one of those sheets, **cancel** and record the blocker.
Auth is for ordinary RE probes (prefs flips that restore, prove scripts,
non-destructive Privacy/admin sheets) only.
