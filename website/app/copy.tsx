'use client';

import { useState } from 'react';

/** A command with a button that copies it. */
export function Copy({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <>
      <code tabIndex={0}>{text}</code>
      <button
        type="button"
        aria-label={`Copy ${text}`}
        onClick={async () => {
          await navigator.clipboard.writeText(text);
          setCopied(true);
          setTimeout(() => setCopied(false), 2000);
        }}
      >
        {copied ? 'Copied' : 'Copy'}
      </button>
      <span className="unseen" role="status">
        {copied && 'Copied'}
      </span>
    </>
  );
}
