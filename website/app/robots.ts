import type { MetadataRoute } from 'next';
import { SITE } from './site';

/** Previews are kept out of search by their noindex tag, which crawlers must be able to read. */
export default function robots(): MetadataRoute.Robots {
  return { rules: { userAgent: '*', allow: '/' }, sitemap: `${SITE}/sitemap.xml` };
}
