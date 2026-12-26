import { useEffect, useState } from 'react';
import * as Y from 'yjs';

// One draft per account, kept for as long as the page is open.
const drafts = new Map<string, Y.Text>();

function openDraft(account: string, initial: string): Y.Text {
  let text = drafts.get(account);
  if (!text) {
    text = new Y.Doc().getText('latex');
    text.insert(0, localStorage.getItem(storageKey(account)) ?? initial);
    drafts.set(account, text);
  }
  return text;
}

const storageKey = (account: string) => `latex-draft:${account}`;

/** The source being written outside any room. It survives leaving the page and reloading. */
export function useSoloDraft(account: string, initial: string): Y.Text {
  const [text] = useState(() => openDraft(account, initial));

  useEffect(() => {
    const save = () => {
      try {
        localStorage.setItem(storageKey(account), text.toString());
      } catch {
        // Storage is full or blocked: the draft then lasts only as long as the page.
      }
    };
    text.observe(save);
    return () => text.unobserve(save);
  }, [account, text]);

  return text;
}
