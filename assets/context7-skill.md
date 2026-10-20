---
name: context7-mcp
description: Use Context7 MCP for current library, framework, SDK and API documentation.
---

When answering library or API questions, use the configured Context7 MCP server instead of relying only on memory. Resolve the library with resolve-library-id, then query-docs for the relevant version and question. If the user supplies an exact /org/project library ID, query it directly. Do not send credentials or private source code in queries.

For authentication, quota or connectivity errors, explain the failure. Do not invent documentation or run npx setup to replace the user's MCP configuration. Kedvio manages installation; `kedvio mcp check context7 --client <client> --online` verifies documentation access and `kedvio mcp auth context7 --client <client>` securely configures a key for managed installations. Replace <client> with codex, claude or opencode for the current client. Account sign-in/key creation requires the user's participation.
