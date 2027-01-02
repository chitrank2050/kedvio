import type { Metadata } from 'next';
import { APP_SOURCE, CLI_SOURCE, DESCRIPTION, DOCS, QUICKSTART, SITE, TITLE } from './site';
import { Copy } from './copy';
import { Fold } from './fold';
import map from './map.json';

/** A picture of the app that follows the visitor's light or dark setting. */
function Shot({ name, size: [width, height], alt }: { name: string; size: [number, number]; alt: string }) {
  return (
    <picture className={name}>
      <source srcSet={`/${name}-dark.webp`} media="(prefers-color-scheme: dark)" />
      <img src={`/${name}-light.webp`} width={width} height={height} loading="lazy" alt={alt} />
    </picture>
  );
}

/** One dash for each file the map leaves out, 47 to a row. */
const left = Array.from(
  { length: map.files - map.listed.length },
  (_, index) => `M${index % 47} ${Math.floor(index / 47) + 0.5}h.7`,
).join('');

/** What Kedvio repeats and folds in the figure, and where each word of it falls. */
const line = 'Retrying connection to registry.npmjs.org in 5 seconds';
const words = [...line.matchAll(/\S+/g)]
  .flatMap(({ 0: word, index }) => [
    `transparent calc(${index} * var(--letter))`,
    `#000 0 calc(${index + word.length} * var(--letter))`,
    `transparent 0`,
  ])
  .join(', ');

const outline = `Outline for src/state/receipt.rs (183 lines, 6.7 KB, Rust):
  …
  /// Ledger entry recording one tool install and every config change it made.
  L024-L042: pub struct Receipt
  L044-L148: impl Receipt
  /// Serializes the receipt to a path under the receipts directory.
  L046-L065: pub fn save(&self, receipts_dir: &Path) -> Result<PathBuf, std::io::Error>
  …
  /// The receipt files of \`tool\`, whatever its version.
  L090-L102: fn files(receipts_dir: &Path, tool: &str) -> impl Iterator<Item = PathBuf>
  …
  /// Whether this receipt records a change to \`client\`.
  L112-L116: pub(crate) fn has_client(&self, client: &str) -> bool
  …
  L150-L160: fn sanitize_component(s: &str) -> String
  …`;

const install = (source: string) => `curl -fsSL ${source}/raw/main/scripts/install.sh | sh`;

const works = [
  ['Outlines, maps and packs', 'Yes', 'Yes', 'Yes'],
  ['Folding repeated output', 'Yes', 'No', 'Yes'],
];

export const metadata: Metadata = { alternates: { canonical: '/' } };

/** What search engines are told about the page, the app and who makes it. */
const person = 'https://chitrankagnihotri.com/#person';
const facts = {
  '@context': 'https://schema.org',
  '@graph': [
    {
      '@type': 'WebSite',
      '@id': `${SITE}/#website`,
      url: `${SITE}/`,
      name: 'Kedvio',
      description: DESCRIPTION,
      inLanguage: 'en',
      publisher: { '@id': person },
    },
    {
      '@type': 'WebPage',
      '@id': `${SITE}/#webpage`,
      url: `${SITE}/`,
      name: TITLE,
      description: DESCRIPTION,
      inLanguage: 'en',
      isPartOf: { '@id': `${SITE}/#website` },
      about: { '@id': `${SITE}/#app` },
    },
    {
      '@type': 'SoftwareApplication',
      '@id': `${SITE}/#app`,
      name: 'Kedvio',
      description: DESCRIPTION,
      url: `${SITE}/`,
      image: `${SITE}/app-light.webp`,
      applicationCategory: 'DeveloperApplication',
      operatingSystem: 'macOS',
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
      softwareHelp: { '@type': 'WebPage', url: DOCS },
      sameAs: [CLI_SOURCE, APP_SOURCE],
      author: { '@id': person },
    },
    {
      '@type': 'Person',
      '@id': person,
      name: 'Chitrank Agnihotri',
      url: 'https://chitrankagnihotri.com',
      sameAs: ['https://github.com/chitrank2050', 'https://www.linkedin.com/in/chitrank-agnihotri/'],
    },
  ],
};

export default function Home() {
  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(facts).replace(/</g, '\\u003c') }}
      />
      <main>
        <Fold />

        <section className="repeat">
          <div className="words">
            <h2>The same line forty times becomes one.</h2>
            <p>
              A build that keeps retrying prints one line over and over, and your agent reads every copy. When the lines
              are exactly the same, Kedvio can pass one on, with&nbsp;a&nbsp;count. This works in Claude Code and
              OpenCode, once you turn it on.
            </p>
            <p>
              Kedvio usually adds a note saying how to get the full output. It saves that on your Mac, including anything
              private it printed. As it saves new ones, it clears those older than 7 days or beyond 50 MB. You can
              change both limits.
            </p>
          </div>
          <figure className="panel">
            <div>
              <p className="note">Command output</p>
              <div role="img" aria-label="Forty identical lines of output, then one that says Connected">
                <div className="copies" style={{ mask: `linear-gradient(to right, ${words})` }} />
                <div className="last" />
              </div>
            </div>
            <div>
              <p className="note">What your agent reads</p>
              <pre>{`${line} [repeated 40 times]\nConnected`}</pre>
              <p className="total">
                <strong>2 lines</strong> and Kedvio&rsquo;s note, instead of 41
              </p>
            </div>
          </figure>
        </section>

        <section className="split map">
          <div className="words">
            <h2>A map of {map.files} files, with the twelve to read first.</h2>
            <p>
              A map ranks files by how much of the code imports them, directly or through other files. This one is
              Kedvio&rsquo;s own source at the command&rsquo;s default size, about 500 tokens. An agent that has never seen the
              repository can begin here.
            </p>
          </div>
          <figure className="panel">
            <ol>
              {map.listed.map(({ path, rank }) => (
                <li key={path}>
                  <code>{path}</code>
                  <span style={{ width: `${(rank / map.listed[0].rank) * 100}%` }} />
                </li>
              ))}
            </ol>
            <svg className="rest" viewBox="0 0 47 7" preserveAspectRatio="none" aria-hidden>
              <path d={left} />
            </svg>
            <p className="note">The other {map.files - map.listed.length} files, left out of the map.</p>
          </figure>
        </section>

        <section className="app">
          <div className="words">
            <h2>See what was left out, day by day.</h2>
            <p>
              Turn on recording, and the app adds up the tokens left out by day, tool and agent.
            </p>
          </div>
          <figure>
            <Shot
              name="app"
              size={[2488, 1650]}
              alt="Overview in the Kedvio app: tokens left out each day this week, split by tool."
            />
            <Shot
              name="activity-narrow"
              size={[908, 764]}
              alt="A chart of tokens left out each day this week, split between outlines and shortened command output."
            />
            <figcaption className="note">
              The pictures show sample data, and tokens are estimates. An outline is compared with the whole file, and
              lines opened later aren&rsquo;t subtracted. &ldquo;bash&rdquo; is command output.
            </figcaption>
          </figure>
        </section>

        <section className="split agree">
          <figure>
            <Shot
              name="review"
              size={[1480, 1000]}
              alt="The Review changes window, listing the two files Kedvio will change for Codex, with Skip and Turn on buttons."
            />
          </figure>
          <div className="words">
            <h2>See the files before they change.</h2>
            <p>
              Turning something on can mean editing your agent&rsquo;s settings. The app lists the files first and waits
              for you. In Terminal, <code>kedvio optimize enable</code> makes the change straight away.
            </p>
            <p>
              <code>kedvio uninstall</code> removes what Kedvio added, along with its history and saved outputs. It
              leaves an entry in your agent&rsquo;s settings if its command, arguments or environment were changed.{' '}
              <a href={`${DOCS}/getting-started/undo#remove-everything`}>What stays behind</a>
            </p>
            <p>
              Kedvio has no telemetry. What it records stays on your Mac.{' '}
              <a href={`${DOCS}/concepts/storage-and-privacy`}>What it keeps</a>
            </p>
          </div>
        </section>

        <section className="setup">
          <div className="words">
            <h2>Connect it, then ask for an outline.</h2>
            <p>
              <a href="#install">Install Kedvio</a> first. These commands are for Claude Code.
              For another agent, replace <code>claude</code> with <code>codex</code> or <code>opencode</code>. The app
              has buttons for the first two steps.
            </p>
          </div>
          <ol>
            <li>
              <h3>Connect your agent to a project</h3>
              <code>
                kedvio mcp connect <span>--client claude</span> <span>--root &quot;$PWD&quot;</span>
              </code>
              <p>
                Run this in your project&rsquo;s folder. Kedvio&rsquo;s tools can then outline, map and pack files there, and
                nothing outside it. For more folders, name them all in one command.
              </p>
            </li>
            <li>
              <h3>Fold repeated output</h3>
              <code>
                kedvio optimize enable <span>--client claude</span>
              </code>
              <p>This is optional. Codex can&rsquo;t fold output, so it gets advice on reading long files instead.</p>
            </li>
            <li>
              <h3>Start a new session and ask</h3>
              <code>Use Kedvio to outline the longest source file here.</code>
              <p>
                You should see your agent call Kedvio. If it forgets to later,{' '}
                <a href={`${DOCS}/getting-started/using-with-your-agent`}>add a short instruction</a>.
              </p>
            </li>
          </ol>
          <div className="gets">
            <figure className="panel">
              <p className="note">Part of an outline, as your agent gets it</p>
              <pre tabIndex={0} role="region" aria-label="Part of an outline">
                {outline}
              </pre>
            </figure>
            <table>
              <caption>What works in each agent</caption>
              <thead>
                <tr>
                  <td />
                  <th scope="col">Claude Code</th>
                  <th scope="col">Codex</th>
                  <th scope="col">OpenCode</th>
                </tr>
              </thead>
              <tbody>
                {works.map(([feature, ...agents]) => (
                  <tr key={feature}>
                    <th scope="row">{feature}</th>
                    {agents.map((answer, index) => (
                      <td key={index} className={answer === 'No' ? 'no' : undefined}>
                        {answer}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="split before">
          <div className="honest">
            <h2>Shorter doesn&rsquo;t always mean cheaper.</h2>
            <div>
              <p>
                Files and command output are only part of what an agent sends. Much of a long conversation can come from
                the provider&rsquo;s cache at a lower price, and if a short version leaves out something the agent
                needed, it may run another command to find it.
              </p>
              <p>
                Kedvio measures sizes in bytes and estimates tokens from them. For your bill, compare the usage your
                provider reports over similar work. <a href={`${DOCS}/concepts/measurements`}>What the numbers mean</a>
              </p>
            </div>
          </div>
          <div className="questions">
            <h2>Before you try it</h2>
            <div>
              <details>
                <summary>Does it send my code anywhere?</summary>
                <p>
                  Kedvio doesn&rsquo;t. It reads files on your Mac, and goes online to download itself, its tools and
                  their updates. Context7, an optional tool it can install, sends its lookups to an outside service.
                  Your agent still sends what it reads to its own provider.
                </p>
              </details>
              <details>
                <summary>Can it change my code?</summary>
                <p>
                  No. Outlines, maps and packs only read your source. What Kedvio edits is your agent&rsquo;s settings,
                  and for some tools your shell&rsquo;s, when you turn something on.
                </p>
              </details>
              <details>
                <summary>Can the agent miss something?</summary>
                <p>
                  An outline leaves out what&rsquo;s inside each function, so the agent has to open the lines it needs.
                  Shortened output keeps one copy of each repeated line, and turns some JSON lists into a table. The
                  original can be fetched back.
                </p>
              </details>
              <details>
                <summary>When won&rsquo;t it help?</summary>
                <p>
                  When a file is short, under about 150 lines, or the agent has to rewrite all of it. If it already
                  knows the name to look for, a text search may be enough.
                </p>
              </details>
              <details>
                <summary>How is it different from RTK?</summary>
                <p>
                  RTK is a separate tool that shortens command output. It knows commands such as <code>git</code> and{' '}
                  <code>cargo test</code>. Kedvio outlines and maps your code, and folds lines that repeat in a row, from any command. You can use both, and Kedvio can install RTK for you.
                </p>
              </details>
              <details>
                <summary>Is it free?</summary>
                <p>Yes. The app and the command are open source, under the MIT or the Apache 2.0 license, whichever you prefer.</p>
              </details>
              <a href={`${DOCS}/questions`}>More questions</a>
            </div>
          </div>
        </section>

        <section className="start" id="install">
          <h2>Try it on your longest file.</h2>
          <p>
            Paste one of these lines into Terminal. You need a Mac with Apple Silicon. The app also needs macOS 14 or newer, and Claude Code, Codex or OpenCode. You can
            also <a href={`${DOCS}/getting-started/install`}>download the app or build it yourself</a>.
          </p>
          <dl>
            <dt>The Mac app. Its setup adds the command</dt>
            <dd>
              <Copy text={install(APP_SOURCE)} />
            </dd>
            <dt>Only the command</dt>
            <dd>
              <Copy text={install(CLI_SOURCE)} />
            </dd>
          </dl>
          <div className="actions">
            <a className="button" href={QUICKSTART}>
              Read the quickstart
            </a>
            <a href={`${DOCS}/getting-started/example`}>See a worked example</a>
          </div>
        </section>
      </main>

      <footer>
        <p>
          <span className="brand">Kedvio</span>
          Made by <a href="https://chitrankagnihotri.com">Chitrank Agnihotri</a>
        </p>
        <nav aria-label="Documentation">
          <a href={QUICKSTART}>Get started</a>
          <a href={`${DOCS}/app/overview`}>Mac app</a>
          <a href={`${DOCS}/reference/cli`}>Commands</a>
          <a href={`${DOCS}/troubleshooting`}>Troubleshooting</a>
        </nav>
        <nav aria-label="Project">
          <a href={CLI_SOURCE}>Command on GitHub</a>
          <a href={APP_SOURCE}>App on GitHub</a>
          <a href={`${DOCS}/concepts/storage-and-privacy`}>Storage and privacy</a>
          <a href={`${CLI_SOURCE}/blob/main/TRADEMARK.md`}>Name and logo</a>
          <a href="/font-licenses.txt">Font licenses</a>
        </nav>
        <p className="legal">
          Free and open source, under the <a href={`${CLI_SOURCE}/blob/main/LICENSE-MIT`}>MIT</a> or the{' '}
          <a href={`${CLI_SOURCE}/blob/main/LICENSE-APACHE`}>Apache 2.0</a> license. Kedvio is an independent project. It
          isn&rsquo;t affiliated with Anthropic, OpenAI or the makers of the agents and tools it works with.
        </p>
      </footer>
    </>
  );
}
