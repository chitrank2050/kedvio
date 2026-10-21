import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { formatJsonl } from './jsonl.mjs';

const script = new URL('./jsonl.mjs', import.meta.url);

test('compacts whitespace without changing token text, keys, types or record order', () => {
  const original = Buffer.from(
    ' { "n": 9007199254740993, "n": -0, "e": 1e400, "s": "a b\\t\\u0061\\\"", "v": [ true, null ] }\r\n [ false, 2 ] ',
  );
  const expected =
    '{"n":9007199254740993,"n":-0,"e":1e400,"s":"a b\\t\\u0061\\\"","v":[true,null]}\n[false,2]\n';
  assert.equal(formatJsonl(original), expected);
  assert.equal(formatJsonl(Buffer.from(expected)), expected);
});

test('rejects malformed JSON, blank records, invalid UTF-8 and BOM', () => {
  for (const input of [
    Buffer.from('{broken\n'),
    Buffer.from('{}\n\n'),
    Buffer.from('   \n'),
    Buffer.from([0xff]),
    Buffer.from('\ufeff{}\n'),
  ]) {
    assert.throws(() => formatJsonl(input));
  }
  assert.equal(formatJsonl(Buffer.alloc(0)), '');
});

test('check never writes, write validates the whole file before replacing it', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'kedvio-jsonl-'));
  try {
    const file = join(dir, 'with spaces.jsonl');
    await writeFile(file, '{ "ok": true }\r\n');
    const run = (mode) =>
      spawnSync(process.execPath, [script.pathname, mode, file], { encoding: 'utf8' });
    assert.equal(run('--check').status, 1);
    assert.equal(await readFile(file, 'utf8'), '{ "ok": true }\r\n');
    assert.equal(run('--write').status, 0);
    assert.equal(await readFile(file, 'utf8'), '{"ok":true}\n');
    assert.equal(run('--check').status, 0);
    const malformed = '{ "ok": true }\n{BROKEN_CONTENT_SENTINEL\n';
    await writeFile(file, malformed);
    const result = run('--write');
    assert.equal(result.status, 1);
    assert.equal(await readFile(file, 'utf8'), malformed);
    assert.ok(!result.stderr.includes('BROKEN_CONTENT_SENTINEL'));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
