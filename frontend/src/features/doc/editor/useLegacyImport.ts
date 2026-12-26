import { useEffect, useState } from 'react';
import type { CollabSession } from '../../../core/collab/useCollabSession';
import { docsApi } from '../../../core/api/docsApi';
import { CONTENT_FIELD } from './extensions';
import { importLegacyHtml } from './legacyImport';

const RETRY_MS = 3000;

/**
 * True once the document is complete. Editing before that would make the server
 * believe there is nothing older left to import.
 */
export function useLegacyImport(session: CollabSession, synced: boolean): boolean {
  const [ready, setReady] = useState(false);

  useEffect(() => {
    if (!synced || ready) return;
    const fragment = session.doc.getXmlFragment(CONTENT_FIELD);
    if (fragment.length > 0) {
      setReady(true);
      return;
    }
    let active = true;
    let retry: number | undefined;
    const load = async () => {
      try {
        const { content } = await docsApi.legacyContent(session.id);
        if (!active) return;
        if (content && fragment.length === 0) importLegacyHtml(session.doc, content);
        setReady(true);
      } catch {
        if (active) retry = window.setTimeout(load, RETRY_MS);
      }
    };
    void load();
    return () => {
      active = false;
      window.clearTimeout(retry);
    };
  }, [session, synced, ready]);

  return ready;
}
