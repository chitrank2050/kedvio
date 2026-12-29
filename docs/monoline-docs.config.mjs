import { loadConfig } from '@chitrank2050/monoline-docs';

const config = await loadConfig({ config: 'monoline-docs.yml', cwd: import.meta.dirname });

// Only the published site is meant for search engines and visitor counts.
const live = process.env.VERCEL_ENV === 'production';
const token = process.env.CLOUDFLARE_WEB_ANALYTICS_TOKEN?.trim();
if (live && token && !/^[a-f0-9]{32}$/i.test(token)) {
  throw new Error('CLOUDFLARE_WEB_ANALYTICS_TOKEN must be 32 hexadecimal characters.');
}

export default {
  ...config,
  indexing: live,
  integrations: {
    scripts:
      live && token ? [`https://static.cloudflareinsights.com/beacon.min.js?token=${token}`] : [],
  },
};
