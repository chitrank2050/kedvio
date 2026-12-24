---
title: 'How Kedvio runs'
seoTitle: 'When Kedvio runs and what stays in memory'
description: 'What runs on your Mac when you use Kedvio, for how long, and what happens when something fails.'
slug: 'concepts/how-kedvio-runs'
---

Kedvio has no background service and no proxy. Your agent talks to its provider directly, and Kedvio never sees your provider API keys in that traffic.

| What                                        | When it runs                                    | When it stops                       |
| :------------------------------------------ | :---------------------------------------------- | :---------------------------------- |
| A command such as `map` or `doctor`         | When you or an agent runs it                    | When it finishes                    |
| The output hook or plugin, if you enable it | After an agent runs a command                   | After handling that one result      |
| `kedvio dashboard`                          | While it's open                                 | When you press `q`                  |
| `kedvio serve --mcp`                        | When an agent or editor you connected starts it | When that session ends              |
| Context7 and Serena                         | When your agent starts them                     | When your agent stops them          |
| Codebase Memory                             | When your agent first uses it                   | It keeps its own background process |

Codebase Memory is made by someone else and can't run without that process. Setup says so before installing it, and the recommended preset leaves it out.

## When something fails

A hook that can't handle a result leaves it as it was. That covers output over 256 KB, a format it doesn't recognise, and an original it couldn't save. Your agent then sees the full output.

Commands that change settings work the other way round. If a file changed since Kedvio looked at it, or can't be read safely, the command stops and says why.

## Tools have your permissions

Kedvio keeps each tool and its Python or Node packages in a separate folder, so they don't clash with yours. That isn't a sandbox. A tool runs with the same access to your files and network as the agent that started it.
