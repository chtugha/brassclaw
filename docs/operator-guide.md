> **Current scope / source correction — 2026-11-26 (F87):** The shared installation owner defines application/worker pairing and checksums. Rust 1.96 is the workspace minimum. A v3 Skill includes prose plus explicitly associated preloadable PythonCode; library presence is not full workflow acceptance. Encryption guarantees apply to the actual secret/encrypted storage boundaries, not all application state. See [AGENTS.md](../AGENTS.md) for the current contracts; older translated feature/configuration descriptions need the actual selected owner before reuse.

# BrassClaw Reborn — Operator Guide

This guide covers deploying, upgrading, and operating BrassClaw Reborn on a
Linux server under systemd. It is written for system administrators setting
up a production or single-host deployment.

---

## Prerequisites (fresh host)

Before running the fresh-install or upgrade sequence, ensure the service user,
directories, and binary are in place.

### On Debian / Ubuntu

```bash
# 1. Create the service user (no home-dir login, no shell):
useradd -r -d /var/lib/brassclaw -s /usr/sbin/nologin brassclaw

# 2. Create the required directories:
install -d -m 0750 -o brassclaw -g brassclaw /var/lib/brassclaw
install -d -m 0750 -o root      -g root      /etc/brassclaw
install -d -m 0755 -o root      -g root      /opt/brassclaw

# 3. Install the binary:
install -m 0755 ./target/release/brassclaw /usr/local/bin/brassclaw
```

### On RHEL / Fedora

Use `/sbin/nologin` instead of `/usr/sbin/nologin` when creating the service user:

```bash
useradd -r -d /var/lib/brassclaw -s /sbin/nologin brassclaw
```

---

## Service Unit Files

Two deployment variants are provided under `deploy/`:

| File | Use case |
|------|----------|
| `deploy/brassclaw.service` | Single-host with embedded Postgres (`local-dev` profile) |
| `deploy/brassclaw-external-pg.service` | Multi-tenant with external Postgres (non-local profiles) |

Copy the appropriate file to `/etc/systemd/system/brassclaw.service` and
complete the `EnvironmentFile=` block before starting the service.

```bash
# Single-host (embedded PG):
cp deploy/brassclaw.service /etc/systemd/system/brassclaw.service

# Multi-tenant (external PG):
cp deploy/brassclaw-external-pg.service /etc/systemd/system/brassclaw.service
```

---

## Environment Variable Model

### Bootstrap tier (inline `Environment=` in the unit file)

These vars are read **before** the database starts. They are safe to set inline
in the unit file because they contain no secret material.

| Variable | Default | Purpose |
|----------|---------|---------|
| `BRASSCLAW_REBORN_HOME` | `~/.brassclaw/reborn` | State root (data dir, embedded PG) |
| `BRASSCLAW_RUNTIME_PROFILE` | `local_dev` | Per-invocation capability policy — see `brassclaw runtime-profile list`. Controls security posture only; Postgres is always the storage backend. `BRASSCLAW_REBORN_PROFILE` (old name) is a **hard startup error** — remove it from any unit files. |
| `BRASSCLAW_REBORN_LOG` | — | Log filter (e.g., `brassclaw=info`) |
| `BRASSCLAW_PG_URL` | — | External Postgres URL; omit to use embedded Postgres |
| `BRASSCLAW_EMBEDDED_PG_PORT` | `5434` | Override embedded Postgres port if 5434 is taken |
| `BRASSCLAW_SECRETS_PASSPHRASE_FILE` | — | Path to master-key file; set **only** when using passphrase-wrapped ceremony |

### Operator-trusted tier (`EnvironmentFile=/etc/brassclaw/secrets.env`)

These vars are read **after** the DB is up. Their *names* are stored in
`brassclaw_config`; their *values* are read from the environment at runtime and
**never persisted** to the DB or any log.

`secrets.env` is read by systemd (running as root) via `EnvironmentFile=`. The
file must be `root:root 0600` — the service process never opens it directly.

Typical contents:

```bash
# BRASSCLAW_SECRETS_PASSPHRASE_FILE: ONLY add this line if you ran
# 'brassclaw secrets rewrap --strategy passphrase-file=...'
# Operators using raw-key-on-disk ceremony must OMIT this line.
# BRASSCLAW_SECRETS_PASSPHRASE_FILE=/var/lib/brassclaw/master.key

BRASSCLAW_REBORN_WEBUI_TOKEN=<your-bearer-token>
BRASSCLAW_REBORN_WEBUI_USER_ID=admin
OPENAI_API_KEY=sk-...
```

> **`master.key` ownership:** If you use the passphrase-wrapped ceremony, the
> `master.key` file is opened by the **service process** (`User=brassclaw`) at
> per-boot unwrap time. It must be `brassclaw:brassclaw 0600` (or
> `root:brassclaw 0640`). A `root:root 0600` file causes `EACCES` and boot
> failure. All setup commands that write `master.key` must run as `sudo -u
> brassclaw` (see sequences below).

---

## Fresh installation and upgrade identity

Use the same service user, `BRASSCLAW_REBORN_HOME`, database selection and tenant
for setup, rewrap and service start. The shipped service uses
`BRASSCLAW_REBORN_HOME=/var/lib/brassclaw`; merely changing HOME would instead
append `.brassclaw/reborn` through default resolution. Check the actual unit and
existing config before choosing the state root. Do not initialize a second state
root while intending to upgrade the service's existing one.

For first installation only, use the actual CLI `config init --help` options
under that explicit state identity. For an upgrade, preserve the existing config,
credential values and key material; do not run `config init --yes` over it.
Follow the supported migration owner for that exact installed version.

Maintain `/etc/brassclaw/secrets.env` as `root:root 0600` using a trusted editor.
Create it only if absent. On upgrade, edit the existing file in place, preserving
all values that remain in use; never replace it from `/dev/null`. Avoid echoing
secrets or writing them into shell history. Configure the service's actual
provider/token variables; placeholders are not usable credentials.

`secrets rewrap --strategy passphrase-file=...` reads an **existing** passphrase
file. It does not generate that file. Prepare a distinct, securely managed,
service-readable passphrase file and retain the current decryption material
before an explicitly intended ceremony. Do not confuse that input with the
existing master-key output. Rewrap must use the same tenant and state root as
the running installation; inspect `secrets rewrap --help` and the actual key owner.

After installing the matching application/worker pair, update the intended unit
and verify its effective state/config/credential identity before startup. Actual
startup and migration results must be checked independently of these instructions.

---

## master.key Ownership Requirements

The passphrase file (`master.key`) is opened by the **service process** at
per-boot unwrap time:

- The file must be owned by the `brassclaw` user: `brassclaw:brassclaw 0600`
  (or `root:brassclaw 0640`).
- A `root:root 0600` file causes `EACCES` and boot failure.
- All commands that create or write `master.key` must run as
  `sudo -u brassclaw` — see the sequences above.

---

## master.key DR Backup Mandate

> ⚠️ **The `master.key` passphrase file MUST be in your disaster-recovery
> backup set, stored separately from the Postgres data directory.**

Loss of `master.key` without a backup means all `brassclaw_secrets` rows
(OAuth tokens, credential-broker credentials) are **permanently
unrecoverable**. Postgres backups alone are not sufficient — the ciphertext
cannot be decrypted without the key.

Recommended approach: store `master.key` in an offline backup or a secret
manager (e.g., Vault, AWS Secrets Manager) separate from the server.

---

## CLI-Only Users and Maintenance

### Config management

All configuration is DB-backed. Use `brassclaw config` to manage it:

```bash
# Show all config keys
brassclaw config list

# Get a single key
brassclaw config get llm.default.model

# Set a key
brassclaw config set llm.default.model gpt-4o

# Remove a key
brassclaw config unset llm.default.model
```

### Pruning old data

The retention sweep runs automatically in the background during `brassclaw
serve`. For manual pruning outside of serve:

```bash
brassclaw maintenance prune-old-data
```

---

## rewrap vs rotate

These are two distinct operations:

| Operation | What it does | When to use |
|-----------|-------------|-------------|
| `brassclaw secrets rewrap --strategy <...>` | Changes the **wrapping ceremony** — e.g., switches from raw-key-on-disk to passphrase-wrapped. Reads the existing master key and re-writes `brassclaw_secrets_master` with the new wrapping. Does **not** generate a new master key; all existing `brassclaw_secrets` rows remain decryptable. | Upgrading ceremony type; migrating from legacy raw-key file. |
| Key rotation (future) | Generates a **new** master key and re-encrypts all `brassclaw_secrets` rows. | Periodic security rotation; suspected key compromise. |

`rewrap` is the operation documented in the §7.1 and §7.2 sequences. It is
sufficient for upgrade deployments and ceremony changes.

### Passphrase change via rewrap

To change the passphrase on an existing passphrase-wrapped key:

```bash
sudo -u brassclaw brassclaw secrets rewrap \
    --tenant default \
    --strategy passphrase-file=/var/lib/brassclaw/master.key.new \
    --old-passphrase-file=/var/lib/brassclaw/master.key.old
```

If the old passphrase is not available interactively, use
`--old-passphrase-file=<path>`. The env vars
`BRASSCLAW_SECRETS_PASSPHRASE_FILE` and `$CREDENTIALS_DIRECTORY` are the
systemd-injected fallbacks for unattended operation.

---

## Troubleshooting

| Symptom | Likely cause | Fix |
|---------|-------------|-----|
| Service exits with `EACCES` | `master.key` is root-owned | Chown to `brassclaw:brassclaw 0600` |
| `boot.initialized` not set after upgrade | `config init` was run on upgrade | Restore from DB backup or run `brassclaw migrate` |
| Embedded PG port in use | Port 5434 occupied | Set `BRASSCLAW_EMBEDDED_PG_PORT=<free-port>` in unit |
| Passphrase mismatch on boot | `rewrap` used wrong `--tenant` | Re-run `rewrap` with the correct `--tenant` value matching `identity.tenant` in `brassclaw_config` |
| PG JIT crash under systemd hardening | `jit=off` missing from `postgresql.conf` | BrassClaw sets `jit=off` in `postgresql.conf` automatically; verify the embedded PG data dir is not stale |
| `brassclaw config get` stops embedded PG | CLI started its own PG and shut it down | CLI uses conditional-shutdown: only shuts down PG if it started it; if a live postmaster is running (from `serve`), it is left running |
