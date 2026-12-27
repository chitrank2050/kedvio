---
title: 'Pack rules'
seoTitle: 'What kedvio pack includes, outlines and masks'
description: 'Which files go into a pack, how it is made to fit, what is masked, and the output formats.'
slug: 'reference/pack-rules'
---

This is the detail behind [Packs](../guides/workspace-packing.md).

## Which files are included

Files are listed in path order. Three kinds of ignore file count, in this order: `.kedvioignore`, `.ignore`, `.gitignore`. They can be in any folder and can use `!` to bring something back. Your global Git ignores, `.git/info/exclude` and ignore files above the folder you pack don't count. Hidden files are included unless ignored.

Always left out:

- `.git`, symbolic links and the output file itself
- other checkouts made with `git worktree` inside the folder. Submodules are included
- images, archives and other binary files, and text that isn't UTF-8

Left out unless you bring them back: `target`, `node_modules`, `dist`, `build`, `.venv`, `__pycache__` and `.DS_Store`. To include one file from such a folder, name both the folder and the file:

```text title=".kedvioignore"
!target/
!target/keep.txt
```

A file over 1 MiB is listed but its contents are skipped. `--max-file-size` changes that, in bytes. If a file can't be read or an ignore file has a mistake in it, the command stops instead of leaving something out quietly.

`--include` and `--exclude` take up to 128 patterns each. They only narrow the choice: they can't bring back an ignored file.

`--changed-since` compares with a commit you already have locally. It never fetches, and it doesn't run your Git hooks or filters. It gives up if Git takes more than five seconds.

## How a pack is made to fit

Sizes are estimated at four bytes per token and include the file names and markup. Your model's own count will differ, so leave some room.

With `--max-tokens`, Kedvio replaces source files with outlines until the pack fits. If outlining a single file is enough, it picks the one that loses the least. Otherwise it starts with the largest files and leaves the usual entry points, such as `main.rs`, until last. Then it goes back and restores any file that fits after all.

JSON, YAML, TOML and CSV files are never outlined. Neither are small files, or ones where Kedvio recognises no declarations.

The same files and options always give the same pack. The output file is replaced only once the new one is complete.

## What is masked

These are masked in any file:

- keys that start with `sk-`, `ghp_`, `github_pat_`, `AKIA` or `ASIA`
- `Bearer` tokens
- private keys in PEM format
- the password in an address such as `postgres://app:password@host/db`

Kedvio also masks a value when its name says it's a secret:

| Name contains                                                                                                 | Masked                             | Left visible                                                  |
| :------------------------------------------------------------------------------------------------------------ | :--------------------------------- | :------------------------------------------------------------ |
| `password`, `passwd`, `passphrase`, `secret`, `token`                                                         | `DB_PASSWORD`, `clientSecret`      | `token_count`, `max_tokens`, `password_policy`, `secret_name` |
| `api key`, `private key`, `signing key`, `encryption key`, `decryption key`, `master key`, `service role key` | `x-api-key`, `SECRET_KEY_BASE`     | `primary_key`, plurals such as `api_keys`                     |
| `pass` or `pwd` after a known account word, such as `db`, `smtp`, `mysql` or `user`                           | `DB_PASS`, `smtpPass`, `MYSQL_PWD` | `APP_PASS`, `MY_PWD`, and `pass` or `pwd` alone               |

Words can be joined in any of the usual ways: `api_key`, `api-key`, `apiKey` or `API_KEY`.

**Not masked, for example:** `APP_PASS`, `ACCESS_KEY`, `SESSION_KEY`, `STRIPE_KEY`, plurals such as `API_KEYS`, `credentials`, webhook addresses, and a password in an address if it contains an unescaped `/`. A value that starts with one of the prefixes above is still masked.

References stay visible because they only name a secret: `$DB_PASSWORD`, `${DB_PASSWORD}` or `${{ secrets.NPM_TOKEN }}`. With a default value, as in `${DB_PASSWORD:-value}`, the whole reference is masked.

In source files, only text in quotes is masked, so `let token = read_token()` stays as it is. Kedvio looks through the whole value: the next line, a list, a wrapper such as `Some("…")` or a fallback such as `unwrap_or("…")`. Quoted text that names a thing, as in `Path::new("…")`, is left. If you pass a secret to a function Kedvio doesn't know, it can be missed.

`--no-redact` turns all of this off.

## Formats

| `--format`      | What you get                                                                               |
| :-------------- | :----------------------------------------------------------------------------------------- |
| `xml` (default) | One `<file>` element per file. Fails on characters XML doesn't allow; use `json` for those |
| `markdown`      | One code block per file                                                                    |
| `json`          | A list with `path`, `mode`, `tokens` and `content`. `tokens` is for that file alone        |

## What --explain prints

A JSON document, schema version 1: every selected file with its size and mode, and the estimate for the whole pack. `omissions` counts what was left out and why, with up to 100 example paths. An ignored folder counts once, because Kedvio doesn't look inside it.
