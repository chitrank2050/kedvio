'use client';

import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { CLI_SOURCE, DOCS, QUICKSTART } from './site';
import { rows, size, type Row } from './rows';

/** The whole file, its outline, or the outline with one declaration open. */
type View = 'whole' | 'outline' | number;

/** How much height a line takes, relative to a readable one. */
function weight(row: Row, view: View): number {
  // Beside opened lines, the other functions keep enough room between them to be pressed.
  if (typeof view === 'number' && row.symbol?.opens && row.line !== view) return 1.5;
  if (view === 'whole' || row.role === 'symbol') return 1;
  if (row.role === 'body' && row.owner === view && row.line <= endOf(view)) return 1;
  if (row.text.trim().length < 4) return 0;
  if (row.role === 'comment') return view === 'outline' ? 0.22 : 0.3;
  return view === 'outline' ? 0.09 : 0.05;
}

const endOf = (line: number) => rows[line - 1].symbol?.end ?? line;

/** Where each line sits, as a share of the sheet's height. */
function places(view: View): number[] {
  const weights = rows.map((row) => weight(row, view));
  const total = weights.reduce((sum, value) => sum + value, 0);
  let above = 0;
  return weights.map((value) => {
    const place = (above + value / 2) / total;
    above += value;
    return place;
  });
}

/**
 * The words of a line as strokes, at the width the text itself will have. A Commit Mono letter is 0.6em wide; `ch`
 * would say so too, but Safari works it out before the font has loaded and keeps the wrong answer.
 */
const letters = (count: number) => `${(count * 0.6).toFixed(1)}em`;

function strokes(text: string): string {
  return [...text.matchAll(/\S+/g)]
    .map(
      (word) =>
        `linear-gradient(currentColor, currentColor) ${letters(word.index)} 0 / ${letters(word[0].length)} 100% no-repeat`,
    )
    .join(', ');
}

const drawn = rows.map((row) => strokes(row.text));

/** A declaration with its name picked out. */
function Signature({ signature, name }: { signature: string; name: string }) {
  const from = signature.search(new RegExp(`\\b${name}\\b`));
  return (
    <>
      {signature.slice(0, from)}
      <b>{name}</b>
      {signature.slice(from + name.length)}
    </>
  );
}

export function Fold() {
  const [view, setView] = useState<View>('whole');
  const touched = useRef(false);
  /** What screen readers are told: changes the visitor makes, but not the fold that runs by itself. */
  const [said, setSaid] = useState('');
  const sheet = useRef<HTMLDivElement>(null);

  // Folds once by itself when the file is in view, so nobody has to press a button to see the point.
  useEffect(() => {
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    let timer: ReturnType<typeof setTimeout>;
    const seen = new IntersectionObserver(
      ([entry]) => {
        if (!entry.isIntersecting) return;
        seen.disconnect();
        timer = setTimeout(() => !touched.current && setView('outline'), still ? 0 : 1400);
      },
      // Once the file reaches the upper half of the screen, however short the screen is.
      { rootMargin: '0px 0px -50%' },
    );
    if (sheet.current) seen.observe(sheet.current);
    return () => {
      seen.disconnect();
      clearTimeout(timer);
    };
  }, []);

  const show = (next: View) => {
    touched.current = true;
    setView(next);
    // Someone may have scrolled a long line sideways; every view starts at the left.
    sheet.current?.scrollTo({ left: 0, behavior: 'instant' });
    const opened = typeof next === 'number' ? rows[next - 1].symbol : undefined;
    const count = opened ? size.opened(next as number, opened.end) : next === 'whole' ? size.whole : size.outline;
    setSaid(
      `${count.toLocaleString('en')} tokens for ${opened ? `the outline and ${opened.name}` : next === 'whole' ? 'the whole file' : 'the outline'}`,
    );
    if (typeof next !== 'number' || !sheet.current) return;
    // Bring the opened lines into view when the button that opened them is further down, as on a phone.
    const { top, height } = sheet.current.getBoundingClientRect();
    const at = places(next);
    const lands = top + at[next - 1] * height;
    const ends = top + at[(opened?.end ?? next) - 1] * height;
    if (lands < 16 || ends > innerHeight) {
      const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
      // Lines just below the window move up only as far as they need to.
      const near = ends > innerHeight ? ends - innerHeight * 0.9 : Infinity;
      scrollBy({ top: Math.min(near, lands - innerHeight * 0.2), behavior: still ? 'auto' : 'smooth' });
      // The button that did this is off the screen now, so the keyboard follows, once the file can be reached.
      const row = sheet.current.children[next - 1] as HTMLElement;
      setTimeout(() => row.focus({ preventScroll: true }));
    }
  };

  const at = places(view);
  const open = typeof view === 'number' ? rows[view - 1].symbol : undefined;
  const whole = view === 'whole';
  const tokens = whole ? size.whole : open ? size.opened(view as number, open.end) : size.outline;

  return (
    <section className="hero" data-view={open ? 'open' : view}>
      <noscript>
        <style>{'.controls,.key,.press{display:none!important}'}</style>
      </noscript>

      <header>
        <span className="brand">
          <img src="/icon.svg" width={28} height={28} alt="" />
          Kedvio
        </span>
        <nav>
          <a href={DOCS}>Docs</a>
          <a href={CLI_SOURCE}>GitHub</a>
        </nav>
      </header>

      <div className="pitch">
        <h1>Give your agent the short version.</h1>
        <p className="what">A Mac app and a command that give Claude Code, Codex and OpenCode less to read.</p>
        <p>
          Coding agents often read a whole file to find one function. With Kedvio connected, yours can read an outline
          first, then open just the lines it needs.
        </p>
        <div className="go">
          <a className="button" href="#install">
            Install
          </a>
          <a href={QUICKSTART}>Read the quickstart</a>
        </div>
      </div>

      <div className="count">
        <p>
          <strong>{tokens.toLocaleString('en')}</strong>
          <span className="share" aria-hidden style={{ '--share': tokens / size.whole } as CSSProperties} />
          <span className="says">
            {whole && `tokens to read all ${size.lines} lines`}
            {view === 'outline' && `tokens for the outline, instead of ${size.whole.toLocaleString('en')}`}
            {open && (
              <>
                tokens for the outline and <code>{open.name}</code>, instead of {size.whole.toLocaleString('en')}
              </>
            )}
          </span>
        </p>
        <p className="key">
          Your agent gets the code you can read and the thick indigo lines. It skips the thin grey ones.
        </p>
        <p className="unseen" role="status">
          {said}
        </p>
      </div>

      <div ref={sheet} className="sheet" role="group" aria-label="receipt.rs" inert={whole}>
        {rows.map((row, index) => {
          const shown = !whole && weight(row, view) >= 1;
          const isOpen = row.line === view;
          const style = {
            '--at': at[index],
            '--line': row.line,
            '--indent': letters(row.text.search(/\S|$/)),
          } as CSSProperties;
          const state = shown ? 'text' : whole || row.role === 'comment' ? 'read' : 'skipped';
          const content = (
            <>
              <span className="number">{row.line}</span>
              <span className="strokes" aria-hidden style={{ background: drawn[index] }} />
              <span className="code">
                {row.symbol && !isOpen ? (
                  <>
                    {row.text.match(/^\s*/)?.[0]}
                    <Signature {...row.symbol} />
                  </>
                ) : (
                  row.text
                )}
              </span>
            </>
          );
          return row.symbol?.opens ? (
            <button
              key={row.line}
              type="button"
              className={`row ${row.role}`}
              data-state={state}
              style={style}
              aria-expanded={isOpen}
              onClick={() => show(isOpen ? 'outline' : row.line)}
            >
              {content}
            </button>
          ) : (
            <div
              key={row.line}
              className={`row ${row.role}`}
              data-state={state}
              style={style}
              aria-hidden={whole || state === 'skipped'}
            >
              {content}
            </div>
          );
        })}
      </div>

      <div className="controls">
        <button type="button" onClick={() => show(whole ? 'outline' : 'whole')}>
          {whole ? 'Fold the file' : 'Unfold the file'}
        </button>
        {open ? (
          <button type="button" onClick={() => show('outline')}>
            Close <code>{open.name}</code>
          </button>
        ) : (
          <button type="button" onClick={() => show(68)}>
            Open <code>load</code>
          </button>
        )}
      </div>

      <p className="note">
        The file is <code>receipt.rs</code>, from Kedvio&rsquo;s own source.{' '}
        <span className="press">Press a function to open it.</span> Tokens are estimated at four bytes each.
      </p>
    </section>
  );
}
