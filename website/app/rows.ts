import receipt from './receipt.json';

/** One line of the file, and the part it plays once the file is folded. */
export type Row = {
  line: number;
  text: string;
  role: 'symbol' | 'comment' | 'body';
  /** First line of the declaration this line belongs to. */
  owner: number;
  /** Set on declarations. */
  symbol?: { signature: string; name: string; end: number; opens: boolean };
};

const symbols = new Map(receipt.symbols.map((symbol) => [symbol.start_line, symbol]));

/** Comment lines the outline prints: the ones directly above a declaration. */
const comments = new Map<number, number>();
for (const { start_line } of receipt.symbols) {
  for (let line = start_line - 1; line > 0; line--) {
    const text = receipt.lines[line - 1].trim();
    if (text.startsWith('///') || text.startsWith('//!')) comments.set(line, start_line);
    else if (text !== '' && !text.startsWith('#[')) break;
  }
}

/** The innermost declaration around a line, or the one before it. */
function ownerOf(line: number): number {
  const before = receipt.symbols.filter((symbol) => symbol.start_line <= line);
  const around = before.filter((symbol) => symbol.end_line >= line);
  return (around.at(-1) ?? before.at(-1) ?? receipt.symbols[0]).start_line;
}

export const rows: Row[] = receipt.lines.map((text, index) => {
  const line = index + 1;
  const found = symbols.get(line);
  if (found) {
    const name = /(?:fn|struct|const|impl|use)\s+(\w+(?:::\w+)*)/.exec(found.signature)?.[1] ?? '';
    return {
      line,
      text,
      role: 'symbol',
      owner: line,
      symbol: {
        /** A declaration spread over several lines is joined into one. */
        signature: found.signature.replace('( ', '(').replace(', )', ')'),
        name,
        end: found.end_line,
        opens: found.end_line > line && found.kind !== 'impl',
      },
    };
  }
  const owner = comments.get(line);
  return owner ? { line, text, role: 'comment', owner } : { line, text, role: 'body', owner: ownerOf(line) };
});

/** Kedvio's own estimate: four bytes to a token. */
const tokens = (bytes: number) => Math.round(bytes / 4 / 5) * 5;

export const size = {
  lines: receipt.lines.length,
  whole: tokens(receipt.bytes),
  outline: tokens(receipt.outlineBytes),
  /** The outline, and then the lines of one declaration. */
  opened(first: number, last: number) {
    const text = receipt.lines.slice(first - 1, last).join('\n') + '\n';
    return tokens(receipt.outlineBytes + new TextEncoder().encode(text).length);
  },
};
