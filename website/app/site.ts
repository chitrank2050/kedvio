/** Where this page and the documentation are served. Set the variables to use other addresses, such as local ones. */
export const SITE = process.env.NEXT_PUBLIC_SITE_URL || 'https://kedvio.chitrankagnihotri.com';
export const DOCS = process.env.NEXT_PUBLIC_DOCS_URL || 'https://docs.kedvio.chitrankagnihotri.com';
export const QUICKSTART = `${DOCS}/getting-started/quickstart`;

export const CLI_SOURCE = 'https://github.com/chitrank2050/kedvio';
export const APP_SOURCE = 'https://github.com/chitrank2050/kedvio-app';

export const TITLE = 'Kedvio | Code outlines for Claude Code, Codex and OpenCode';
export const DESCRIPTION =
  'A free Mac app and command that show coding agents an outline of a file before they read all of it. Works with Claude Code, Codex and OpenCode.';

/** Only the published site is meant for search engines and visitor counts. */
export const LIVE = process.env.VERCEL_ENV === 'production';
