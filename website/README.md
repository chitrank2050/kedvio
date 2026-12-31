# Kedvio home page

One page for the app and the command. The documentation is a separate site in `docs/`.

```sh
npm ci
cp .env.example .env.local
npm run dev
```

The page opens at <http://127.0.0.1:3010>. `.env.example` points both sites at your Mac. Without it, a build uses the published addresses in `app/site.ts`.

## Data and pictures

- `app/receipt.json` is `src/state/receipt.rs` from Kedvio 0.5.8 line by line, with its outline from `kedvio outline --json`. The page shows real sizes, so update the lines and the outline together, and the outline in `app/page.tsx`.
- `app/map.json` is what `kedvio map .` lists for this repository, without `website/`.
- `app/site.ts` has the addresses of both repositories. The install lines are made from them.
- `public/` has the app in light and dark, with sample data only. The `narrow` pictures are for phones.
- `app/opengraph-image.png` is the preview shown when someone shares a link. It is the first screen at 1200 by 630, without its buttons.

## Host the page

It isn't online yet. Import the repository in Vercel as a project of its own, set its root directory to `website`, and give it the address in `app/site.ts`. It builds only from `main`, and only when this folder changed.

Set `CLOUDFLARE_WEB_ANALYTICS_TOKEN` to the site token from Cloudflare Web Analytics to count visits. Only the published site counts them, and only that one lets search engines in.
