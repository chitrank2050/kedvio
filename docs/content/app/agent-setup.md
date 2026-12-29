---
title: 'Agent setup'
seoTitle: 'Set up tools and MCP servers for each agent'
description: 'Turn things on or off for each agent, and check every change first.'
slug: 'app/agent-setup'
---

The **Tools**, **MCP servers** and **Optimizer** pages change how your agents are set up. Start a new session in the agent after a change, because open sessions keep their old setup.

## Review each change

You see the files that will change, and nothing is written until you agree. Each file is copied first. The list is good for 15 minutes. If you wait longer, or a file changes in the meantime, Kedvio makes a new one and shows it again.

A few changes show the command to confirm, without a list of files: turning an MCP server on or off, recording MCP calls, **Update all**, and the limits for saved outputs.

## Tools

The six tools Kedvio can install, with their version and the agents that have them. [Choose tools](../tools/overview.mdx) helps you pick one.

"On, set up outside Kedvio" means that you or another program added the tool. Kedvio leaves it alone.

## MCP servers

An agent has to be told about every tool a server offers, in every session. If you rarely use one, turn it off here. It stays installed.

**Kedvio server** is Kedvio's own. It lets an agent outline, map and pack files in the folder you choose. [Get started](../getting-started/quickstart.mdx#3-connect-an-agent) shows how to connect it.

**Response cost** adds up what each server's answers put into the conversation. Turn it on for each agent in that card. It works with Claude Code and Codex, and keeps names, sizes and times, never what was sent or returned. Codex asks you to approve the hook first.

## Optimizer

This is where you turn on [shorter command output](../guides/shorter-output.mdx) for Claude Code and OpenCode. Codex can't do that, so it gets written advice on reading files, which it may ignore.

"Configured" means that the setup is in place. To see whether the agent used it, look at **Events**.
