---
title: "Troubleshooting Guide"
description: "Troubleshooting Guide usage, behavior and limits for the Kedvio CLI."
slug: "troubleshooting"
---

This guide covers common issues, diagnostic procedures, and self-healing tools in Kedvio.

---

## 1. Quick Diagnostics: `doctor` and `repair`

Kedvio includes a built-in doctor command to inspect your environment, verify managed runtimes, check symlink integrity, and detect configuration drift across all supported clients.

### Run Health Diagnosis

```bash
kedvio doctor
```

For programmatic or CI inspection, pass `--json`:

```bash
kedvio doctor --json
```

### Automatic Repair

If `kedvio doctor` flags repairable issues (such as broken symlinks, drifted prompt cache order, or missing configuration blocks), run:

```bash
# Preview actions without making changes
kedvio repair --dry-run

# Apply recommended repairs with confirmation
kedvio repair

# Apply all repairs without prompting
kedvio repair -y
```

> [!NOTE]
> `kedvio repair` will never overwrite modifications you manually made to your client configuration files. User-modified entries are preserved.

---

## 2. Terminal Dashboard Issues (`kedvio dashboard`)

### Terminal Window Too Small

The interactive dashboard requires a minimum terminal geometry of **80 columns by 20 rows** to render stat cards, tables, and gauges cleanly.

- If your terminal is too small, resize the window or zoom out (`Cmd -`).
- Check that your terminal emulator supports truecolor RGB (standard in iTerm2, Ghostty, Alacritty, Kitty, and Apple Terminal).

### Restoring Shell After Unexpected Disconnect

The dashboard uses an RAII cleanup guard that disables raw mode and leaves the alternate screen on exit (`q` or `Esc`). If your SSH session or terminal emulator crashes forcefully while running the dashboard:

```bash
reset
```

---

## 3. Tool Output Artifacts & Breadcrumb Recovery

### "Artifact not found" when running `kedvio expand <id>`

When tool output is folded or compacted into TOON format, Kedvio saves the raw output in `~/.local/state/kedvio/artifacts/<sha256>.log`.

If `kedvio expand <id>` reports that the artifact does not exist:

1. Verify the artifact ID from the breadcrumb string.
2. Check whether the artifact is still present; explicit pruning or deletion may have removed it:

   ```bash
   kedvio artifacts list
   ```

3. Run `kedvio artifacts prune --days <N> --max-mb <MB>` for a one-time cleanup by age and active-store size. Kedvio already deletes originals older than 7 days, and the oldest ones past 50 MB, when it saves a new one, checking at most once an hour. This command does not change those limits; `kedvio artifacts limits` does.

---

## 4. MCP Schema Compacting & Recovery

### Restoring Original Uncompacted Schemas

If an agent or custom MCP client fails to parse minified schemas, or requires the full descriptive docstrings:

```bash
# Revert minified schemas to original uncompacted backups
kedvio mcp uncompact --client claude
```

---

## 5. Client Detection & Configuration Drift

### Client Not Detected

If `kedvio doctor` reports a client as `(not detected)`:

1. Verify that the client binary is installed and executable in your `PATH`:

   ```bash
   which claude     # Claude Code CLI
   which opencode   # OpenCode CLI
   which codex      # OpenAI Codex CLI
   ```

2. Verify that the client's home configuration directory exists:
   - Claude Code: `~/.claude.json` and `~/.claude/`
   - OpenCode: `~/.config/opencode/`
   - Codex: `~/.codex/config.toml`
3. If installed in a custom directory, verify that your shell environment exports the binary path to `$PATH` before running `kedvio setup`.

### Configuration Drift & Restoring Backups

Before modifying any client configuration file, Kedvio writes a timestamped backup to:

```text
~/.local/state/kedvio/backups/
```

If a client configuration becomes malformed or you wish to revert to a prior state:

1. List available backups:

   ```bash
   ls -la ~/.local/state/kedvio/backups/
   ```

2. Copy the desired backup over your active client configuration (e.g. `cp ~/.local/state/kedvio/backups/claude.json.<timestamp> ~/.claude.json`).
3. Run `kedvio doctor` to verify system health.

---

## 6. Shell PATH and Command Availability

### `kedvio` or managed tools (`rtk`) not found

Kedvio places managed symlinks and binaries in `~/.local/bin`. If your terminal cannot find `kedvio` or `rtk`:

1. Check that `~/.local/bin` is in your `PATH`:

   ```bash
   echo $PATH | grep -q "$HOME/.local/bin" && echo "OK" || echo "Missing"
   ```

2. If missing, add it to your shell profile:
   - **Zsh (`~/.zshrc`)**:

     ```bash
     export PATH="$HOME/.local/bin:$PATH"
     ```

   - **Bash (`~/.bashrc` or `~/.bash_profile`)**:

     ```bash
     export PATH="$HOME/.local/bin:$PATH"
     ```

   - **Fish (`~/.config/fish/config.fish`)**:

     ```fish
     fish_add_path ~/.local/bin
     ```

3. Reload your shell: `exec $SHELL -l`.

---

## 7. State Locks & Stale Processes

### "Acquiring state lock failed" or concurrent run errors

Kedvio acquires an exclusive advisory file lock (`~/.local/state/kedvio/lock`) to prevent concurrent executions from corrupting configs or install states.

If a previous process was terminated forcefully (e.g. `kill -9` or a power loss) and leaves a lock held:

1. Verify no other `kedvio` process is running:

   ```bash
   ps aux | grep kedvio
   ```

2. Once confirmed that no active processes exist, remove the stale lock file:

   ```bash
   rm -f ~/.local/state/kedvio/lock
   ```

3. Re-run your command.

---

## 8. Metrics & Savings Ledger

### Repairing or Resetting the Metrics Ledger

Kedvio stores offline metrics in an append-only ledger (`~/.local/state/kedvio/metrics.jsonl`).

- A damaged line costs only itself. Reports read every other event and say how many lines they skipped, and recording continues unless the last line is unfinished. `kedvio doctor` reports the damage. To rewrite the ledger with every readable event:

  ```bash
  kedvio repair --tool metrics
  ```

  The original is first copied to `metrics.corrupt.<time>` in the same folder; if that fails, nothing changes. The same copy is made whenever Kedvio has to rewrite a damaged ledger. `metrics reset` doesn't delete these copies; remove them yourself once you no longer need them. A ledger written by a newer Kedvio version isn't repaired; update Kedvio instead.

- To prune or clear stored events:

  ```bash
  # Prune events older than a specific date
  kedvio metrics prune --before 2026-01-01T00:00:00Z --yes

  # Reset and clear all stored metrics events
  kedvio metrics reset --yes
  ```

- If you wish to disable metric collection entirely:

  ```bash
  kedvio metrics disable
  ```

---

## 9. Clean Uninstall

If you wish to remove Kedvio and all of its managed runtimes, receipts, and configurations:

```bash
# Remove managed tools, hooks, and clean client configurations
kedvio uninstall --purge
```

Alternatively, use the standalone uninstaller script if the `kedvio` binary was already removed:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | bash -s -- --purge
```
