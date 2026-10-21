// Development-only JSONL whitespace formatting; values are never reserialized.
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { chmod, lstat, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));

export function formatJsonl(bytes) {
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
  if (!text) return '';
  const lines = text.split('\n');
  if (lines.at(-1) === '') lines.pop();
  return lines
    .map((line) => {
      // Only validate: stringify(parse(line)) would change numbers and duplicate keys.
      JSON.parse(line);
      let quoted = false;
      let escaped = false;
      let output = '';
      for (const char of line) {
        if (quoted) {
          output += char;
          if (escaped) escaped = false;
          else if (char === '\\') escaped = true;
          else if (char === '"') quoted = false;
        } else if (char === '"') {
          quoted = true;
          output += char;
        } else if (char !== ' ' && char !== '\t' && char !== '\r') {
          output += char;
        }
      }
      return output + '\n';
    })
    .join('');
}

async function replace(file, formatted, mode) {
  const temporary = join(dirname(file), `.jsonl-format-${randomUUID()}.tmp`);
  try {
    await writeFile(temporary, formatted, { flag: 'wx', mode });
    await chmod(temporary, mode);
    await rename(temporary, file);
  } finally {
    await rm(temporary, { force: true });
  }
}

async function main(args) {
  const mode = args.shift();
  if (mode !== '--check' && mode !== '--write') throw new Error('arguments');
  if (args[0] === '--') args.shift();
  if (args.some((file) => !/\.(jsonl|ndjson)$/.test(file))) throw new Error('arguments');
  const ignored = new Set(
    (await readFile(new URL('../../.jsonlformatignore', import.meta.url), 'utf8'))
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line && !line.startsWith('#')),
  );
  const files = args.length
    ? args
    : execFileSync('git', ['ls-files', '-z', '--', '*.jsonl', '*.ndjson'], {
        cwd: root,
        encoding: 'utf8',
      })
        .split('\0')
        .filter(Boolean)
        .map((file) => join(root, file));
  let failed = false;
  for (const file of files) {
    const label = relative(root, resolve(file)).replaceAll('\\', '/');
    if (ignored.has(label)) continue;
    try {
      const stat = await lstat(file);
      if (!stat.isFile()) throw new Error('file_type');
      const original = await readFile(file);
      const formatted = formatJsonl(original);
      if (!original.equals(Buffer.from(formatted))) {
        if (mode === '--write') await replace(file, formatted, stat.mode & 0o777);
        else failed = true;
        console.log(`${mode === '--write' ? 'Formatted' : 'Needs formatting'}: ${label}`);
      }
    } catch {
      // Parser diagnostics can contain source excerpts; report only the filename.
      console.error(`Invalid JSONL or unreadable file: ${label}`);
      failed = true;
    }
  }
  if (failed) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main(process.argv.slice(2)).catch(() => {
    console.error('Usage: node scripts/format/jsonl.mjs --check|--write [--] [files...]');
    process.exitCode = 1;
  });
}
