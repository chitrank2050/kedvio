# Kedvio documentation sources

[`content/`](content/index.mdx) holds the user documentation. It is the only folder published on the docs site; everything else here is for people working on Kedvio.

| Folder         | What's in it                                                                                 |
| :------------- | :------------------------------------------------------------------------------------------- |
| `content/`     | User documentation                                                                           |
| `development/` | [Local builds](development/local-cargo.md) and [acceptance tests](development/acceptance.md) |
| `release/`     | The [maintainer runbook](release/maintainer-runbook.md), live acceptance and release notes   |
| `evaluations/` | Dated measurements. Each result applies only to the versions and inputs it names             |
| `plans/`       | Past designs. [PLAN.md](../PLAN.md) is the only active one                                   |
| `archive/`     | Finished plans                                                                               |

## Preview the site

The site is built with [Monoline Docs](https://www.npmjs.com/package/@chitrank2050/monoline-docs) and needs Node.js 24.14 or newer. From this folder:

```sh
npm ci
npm run dev
npm run build
```

`npm run build` writes the site to `dist/` and fails on a broken link between pages. The settings and the sidebar are in `monoline-docs.yml`.

The site isn't hosted yet. Before it is, set `site` to its address and remove `indexing: false`.

## Writing a page

- Start with `title` and `description`. The title is the page's only top heading, so sections start at `##`.
- Link to another page by its Markdown file. Link to a file outside `content/` by its GitHub address, because the site can't reach it.
- Add the page to `navigation` in `monoline-docs.yml`.
- Check commands against `kedvio <command> --help`. Don't state a saving without saying what was measured.
