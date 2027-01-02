---
title: 'Common questions'
seoTitle: 'Common questions about Kedvio'
description: 'Short answers about cost, privacy, languages, agents and RTK.'
slug: 'questions'
---

## Will I pay less?

Maybe, and Kedvio can't tell you. It knows how much shorter a file or an output became. Your bill also depends on the prompt cache, the agent's replies and how many turns it takes. [What the numbers mean](concepts/measurements.md) explains how to check it for your own work.

## Is my code sent?

Not by Kedvio. It reads files on your Mac, has no telemetry, and goes online to download itself, its tools and their updates. Your agent still sends what it reads to its own provider, as it did before.

Of the tools Kedvio can install, [Context7](tools/context7.md) sends its lookups to an outside service. [Storage and privacy](concepts/storage-and-privacy.md) lists what is kept on your Mac.

## Can it change code?

No. Outlines, maps and packs only read your source. A pack is written to the file you name, and replaces it if it exists. Kedvio edits your agents' settings when you turn something on, and [What it changes](getting-started/what-it-changes.md) lists each file.

## Can it hide an error?

An outline leaves out function bodies, so the agent has to open the lines it needs. Shorter output folds only lines that are exactly the same, and [keeps the original](guides/shorter-output.mdx#get-the-original-back). RTK, if you install it, [leaves out more](tools/rtk.md#what-it-can-hide).

## Which agents?

Claude Code, Codex and OpenCode. [Editors](agents/editors.md) such as VS Code and Cursor can use outlines, maps and packs too.

| Feature                | Claude Code | Codex | OpenCode |
| :--------------------- | :---------- | :---- | :------- |
| Outlines, maps, packs  | Yes         | Yes   | Yes      |
| Shorter command output | Yes         | No    | Yes      |
| Recording MCP calls    | Yes         | Yes   | No       |

Codex doesn't let another program change a command's output.

## Which languages?

Outlines and maps work with Rust, TypeScript, JavaScript, Python and Swift. For Markdown, an outline lists the headings. Packs and shorter output work with any text.

## Windows or Linux?

Neither. Kedvio runs only on Macs with Apple Silicon. The app needs macOS 14 or newer.

## Kedvio or RTK?

They do different jobs, and you can use both. [RTK](tools/rtk.md) knows commands such as `cargo test` and `git`, and prints a shorter version of each. Kedvio gives an agent outlines and maps of code, and folds lines that repeat in any command. If long test logs are your only problem, RTK alone is enough. Kedvio can install it for you.

## Do I need the app?

No. The command works by itself. The app is easier for seeing what was saved, and it shows each change to your agents' settings before it's made.

## Is it always running?

No. Kedvio starts when you or your agent need it, and then stops. [What keeps running](getting-started/what-it-changes.md#what-keeps-running) has the one exception, Codebase Memory.

## Is it free?

Yes. The command and the app are open source, under the MIT or the Apache 2.0 license, whichever you prefer. The [other tools](tools/overview.mdx#licenses) have their own licenses, and Kedvio downloads each one from its makers. `kedvio licenses` prints the licenses of the libraries built into Kedvio.

The licenses cover the code, not the [Kedvio name and logo](https://github.com/chitrank2050/kedvio/blob/main/TRADEMARK.md).

## Who is behind it?

[Chitrank Agnihotri](https://chitrankagnihotri.com). Kedvio is an independent project. It isn't affiliated with Anthropic, OpenAI or the makers of the agents and tools it works with.
