import type { Metadata, Viewport } from 'next';
import Script from 'next/script';
import type { ReactNode } from 'react';
import '@fontsource-variable/mona-sans/wdth.css';
import '@fontsource/commit-mono/latin-400.css';
import './globals.css';
import { DESCRIPTION, LIVE, SITE, TITLE } from './site';

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: TITLE,
  description: DESCRIPTION,
  authors: [{ name: 'Chitrank Agnihotri', url: 'https://chitrankagnihotri.com' }],
  openGraph: { type: 'website', url: '/', siteName: 'Kedvio', title: TITLE, description: DESCRIPTION, locale: 'en_US' },
  twitter: { card: 'summary_large_image' },
  robots: LIVE ? { index: true, follow: true, 'max-image-preview': 'large', 'max-snippet': -1 } : { index: false },
};

export const viewport: Viewport = {
  themeColor: [
    { media: '(prefers-color-scheme: light)', color: '#f4f4f6' },
    { media: '(prefers-color-scheme: dark)', color: '#1a1a1e' },
  ],
};

/** Counts visits without cookies. Does nothing until the token is set on the published site. */
function Analytics() {
  const token = process.env.CLOUDFLARE_WEB_ANALYTICS_TOKEN?.trim();
  if (!LIVE || !token) return null;
  if (!/^[a-f0-9]{32}$/i.test(token))
    throw new Error('CLOUDFLARE_WEB_ANALYTICS_TOKEN must be 32 hexadecimal characters.');
  return (
    <Script src="https://static.cloudflareinsights.com/beacon.min.js" data-cf-beacon={JSON.stringify({ token })} />
  );
}

export default function RootLayout({ children }: { children: ReactNode }) {
  // Stops iPhones enlarging some of the text when turned sideways. Here because the build drops it from the stylesheet.
  return (
    <html lang="en" style={{ WebkitTextSizeAdjust: '100%' }}>
      <body>
        {children}
        <Analytics />
      </body>
    </html>
  );
}
