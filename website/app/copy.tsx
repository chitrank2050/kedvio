'use client';

import { useRef, useState } from 'react';

/** A command with a button that copies it. */
export function Copy({ text }: { text: string }) {
  const [said, setSaid] = useState('');
  const command = useRef<HTMLElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  async function copy() {
    clearTimeout(timer.current);
    setSaid('');
    try {
      await navigator.clipboard.writeText(text);
      setSaid('Copied');
    } catch {
      // The browser said no, so the command is selected, ready to copy by hand.
      if (command.current) getSelection()?.selectAllChildren(command.current);
      setSaid('Press ⌘C');
    }
    timer.current = setTimeout(() => setSaid(''), 3000);
  }

  return (
    <>
      <code ref={command} tabIndex={0}>
        {text}
      </code>
      <button type="button" aria-label={`Copy ${text}`} onClick={copy}>
        {said || 'Copy'}
      </button>
      <span className="unseen" role="status">
        {said}
      </span>
    </>
  );
}
