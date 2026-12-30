---
title: 'Files and folders'
seoTitle: 'Where Kedvio keeps its files'
description: 'What Kedvio keeps in its own folder, and how to move it.'
slug: 'reference/files-and-folders'
---

Kedvio keeps everything it stores in one folder, readable only by you:

```text
~/Library/Application Support/Kedvio
```

Set `KEDVIO_ROOT` to the full path of another folder to use that instead. A folder that already exists keeps its permissions. You'll only see the files for features you've used.

## Tools

| Folder      | What's in it                                                                                                                                                    |
| :---------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tools/`    | One folder for each tool you installed, such as `rtk/` or `serena/`                                                                                             |
| `runtimes/` | Kedvio's own Python 3.12 and Node.js 22                                                                                                                         |
| `receipts/` | What Kedvio installed and wrote to agent settings, with copies of those settings from before. One file for each tool and version, such as `ponytail-1_0_0.json` |
| `staging/`  | Downloads being checked and installed                                                                                                                           |
| `cache/`    | Converted documents and Codebase Memory indexes. It doesn't expire by itself                                                                                    |

## Your data

| File or folder            | What's in it                                                                                  |
| :------------------------ | :-------------------------------------------------------------------------------------------- |
| `artifacts/`              | Original outputs, saved when output is shortened. They can contain anything a command printed |
| `artifacts.limits.json`   | Your limits for saved outputs, if you changed them                                            |
| `metrics.jsonl`           | Recorded sizes, if recording is on                                                            |
| `metrics.corrupt.*`       | The original of a damaged record, kept before a repair                                        |
| `transcripts/`            | Codex transcript counts, if you turned them on                                                |
| `transcripts-claude/`     | Claude Code transcript counts, if you turned them on                                          |
| `rtk-sandbox-totals.json` | RTK totals from sandboxed Codex sessions                                                      |
| `credentials/`            | Your Context7 API key, if you added one                                                       |

## The Mac app

| File or folder              | What's in it                                                                      |
| :-------------------------- | :-------------------------------------------------------------------------------- |
| `management/backups/`       | Copies of files from before a change, also from `optimize`. They can contain keys |
| `management/installations/` | The transcript folder's path, if you allowed it in the app                        |
| `management/key`            | Signs the files in `management/`, so a changed one is refused                     |
| `backups/`                  | Older install records, and tools and saved outputs you removed in the app         |
| `bin/`                      | A copy of `kedvio`, if the app installed one here                                 |

`management/` also has `plans/`, `operations/`, `releases/`, `cancellations/` and `learning/`, which hold plans and their results.

## Switches and locks

| File or folder         | What it's for                                     |
| :--------------------- | :------------------------------------------------ |
| `metrics.enabled`      | Present while recording is on                     |
| `optimizer.enabled`    | Present while `kedvio optimize` is on             |
| `artifacts.pruned`     | Time of the last automatic clean-up               |
| `lock`, `metrics.lock` | Stop two commands changing the same thing at once |
| `logs/`                | Empty. Kedvio writes no log files                 |

Agent settings and plugins stay in each agent's own folders. The pages for [Claude Code](../agents/claude-code.md), [Codex](../agents/codex.md) and [OpenCode](../agents/opencode.md) list them.
