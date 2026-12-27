# Kedvio documentation sources

[`content/`](content/) holds the user documentation. It is the only folder published on the docs site; everything else here is for people working on Kedvio.

| Folder         | What's in it                                                                                                                                                                                                                                                       |
| :------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `content/`     | User documentation                                                                                                                                                                                                                                                 |
| `development/` | [Local builds](development/local-cargo.md), [acceptance tests](development/acceptance.md), and the full rules for the [MCP server](development/mcp-server.md), [transcripts](development/transcripts.md) and [JSON interface](development/management-interface.md) |
| `release/`     | The [maintainer runbook](release/maintainer-runbook.md), live acceptance and release notes                                                                                                                                                                         |
| `evaluations/` | Dated measurements. Each result applies only to the versions and inputs it names                                                                                                                                                                                   |
| `plans/`       | Past designs. [PLAN.md](../PLAN.md) is the only active one                                                                                                                                                                                                         |
| `archive/`     | Finished plans                                                                                                                                                                                                                                                     |

## Preview the site

The site is built with [Monoline Docs](https://www.npmjs.com/package/@chitrank2050/monoline-docs) and needs Node.js 24.14 or newer. From this folder:

```sh
npm ci
npm run dev
npm run build
```

`npm run build` writes the site to `dist/` and fails on a broken link between pages. The settings and the sidebar are in `monoline-docs.yml`.

## Host the site

The site isn't hosted yet. Two setups are ready, and neither runs by itself:

| Host         | Setup                                                                                    | While this repository is private                                                      |
| :----------- | :--------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------ |
| Vercel       | [`vercel.json`](vercel.json). Import the repository and set its root directory to `docs` | Fine for a repository owned by a personal account, on the free Hobby plan             |
| GitHub Pages | [`docs-pages.yml`](../.github/workflows/docs-pages.yml). Start it by hand from `main`    | Needs a paid GitHub plan. On GitHub Free the repository [must be public][pages-plans] |

Either way the site itself is public. Once Vercel is connected, it builds every push, so connect it only when you want that. Its [Git page][vercel-git] rules out private repositories of an organization on Hobby, and its [terms][vercel-terms] limit Hobby to personal or non-commercial use.

Both builds ask search engines to stay away. To launch, set `site` to the final address, set `seo.socialImage`, and remove `indexing: false` from `monoline-docs.yml`, the workflow and `vercel.json`.

[pages-plans]: https://docs.github.com/en/pages/getting-started-with-github-pages/creating-a-github-pages-site
[vercel-git]: https://vercel.com/docs/git
[vercel-terms]: https://vercel.com/legal/terms

## Writing a page

- Start with `title` and `description`. The title is the page's only top heading, so sections start at `##`.
- Link to another page by its file, `.md` or `.mdx`. Link to a file outside `content/` by its GitHub address, because the site can't reach it.
- Use `.mdx` only when a page needs cards, steps or a FAQ. Give `LinkCard` a site address such as `/guides/dashboard`.
- Keep colours and spacing in `assets/site.css`, which loads after the package's styles.
- Add the page to `navigation` in `monoline-docs.yml`.
- Check commands against `kedvio <command> --help`. Don't state a saving without saying what was measured.
- Run the example and paste what it printed. Fence commands as `sh` and output as `text`; the site shows them differently.
- Give a limit only if it changes what the reader does. Exact rules go in `development/`.
- Say each warning once, on the page where it matters, and link to it from elsewhere.
