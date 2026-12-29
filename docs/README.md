# Kedvio documentation sources

[`content/`](content) holds the user documentation. It is the only folder published on the docs site; everything else here is for people working on Kedvio.

| Folder         | What's in it                                                                                                                                                                                                                                                       |
| :------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `content/`     | User documentation                                                                                                                                                                                                                                                 |
| `development/` | [Local builds](development/local-cargo.md), [acceptance tests](development/acceptance.md), and the full rules for the [MCP server](development/mcp-server.md), [transcripts](development/transcripts.md) and [JSON interface](development/management-interface.md) |
| `release/`     | The [maintainer runbook](release/maintainer-runbook.md), and live acceptance                                                                                                                                                                                       |

## Preview the site

The site is built with [Monoline Docs](https://www.npmjs.com/package/@chitrank2050/monoline-docs) and needs Node.js 24.14 or newer. From this folder:

```sh
npm ci
npm run dev
npm run build
```

`npm run build` writes the site to `dist/` and fails on a broken link between pages. The settings and the sidebar are in `monoline-docs.yml`.

## Host the site

The site isn't online yet. [`vercel.json`](vercel.json) is ready for [Vercel](https://vercel.com): import the repository as a project of its own and set its root directory to `docs`. The home page in `website/` is a second project. Each one builds only from `main`, and only when its own folder changed.

| Setting                          | Value                                                                        |
| :------------------------------- | :--------------------------------------------------------------------------- |
| Address                          | `docs.kedvio.chitrankagnihotri.com`, also in `site` in `monoline-docs.yml`   |
| `CLOUDFLARE_WEB_ANALYTICS_TOKEN` | The site token from Cloudflare Web Analytics. Without it, nothing is counted |

The published site is public even while the repository is private. [`monoline-docs.config.mjs`](monoline-docs.config.mjs) lets search engines in and counts visits only there. Every other build asks search engines to stay away.

## Writing a page

- Start with `title` and `description`. The title is the page's only top heading, so sections start at `##`.
- Link to another page by its file, `.md` or `.mdx`. Link to a file outside `content/` by its GitHub address, because the site can't reach it.
- Use `.mdx` only when a page needs cards, steps or a FAQ. Give `LinkCard` a site address such as `/guides/terminal-savings`.
- Keep colours and spacing in `assets/site.css`, which loads after the package's styles.
- Add the page to a section of `navigation` in `monoline-docs.yml`, as a plain link and not in a group. Restart `npm run dev` afterwards.
- Give Terminal and App tabs `sync="package-manager"`. It's the only sync group the package has, and it makes one choice apply to every page.
- Keep section headings to about 20 characters, so each one fits on a single line under "On this page". If that list has to scroll, split the page.
- Keep commands under about 58 characters a line, and break longer ones with `\`.
- Check commands against `kedvio <command> --help`. Don't state a saving without saying what was measured.
- Run the example and paste what it printed. Show what a command prints right after it, so readers can tell that it worked. Fence commands as `sh` and output as `text`; the site shows them differently.
- Give a limit only if it changes what the reader does. Exact rules go in `development/`.
- Say each warning once, on the page where it matters, and link to it from elsewhere.
