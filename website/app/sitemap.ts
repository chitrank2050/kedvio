import type { MetadataRoute } from 'next';
import { SITE } from './site';

/** The documentation has a sitemap of its own. */
export default function sitemap(): MetadataRoute.Sitemap {
  return [{ url: `${SITE}/` }];
}
