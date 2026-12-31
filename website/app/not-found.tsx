import type { Metadata } from 'next';
import { QUICKSTART } from './site';

export const metadata: Metadata = { title: 'Page not found: Kedvio' };

export default function NotFound() {
  return (
    <main>
      <section className="start">
        <h1>There&rsquo;s no page here.</h1>
        <p>
          Try the <a href="/">home page</a> or the <a href={QUICKSTART}>quickstart</a>.
        </p>
      </section>
    </main>
  );
}
