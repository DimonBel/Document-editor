import { useEffect, useRef, useState } from 'react';
import { message } from 'antd';
import { WebsocketProvider } from 'y-websocket';
import * as Y from 'yjs';
import { presenceUser } from './presence';

/** Which service holds the shared document. */
export type CollabKind = 'doc' | 'room';

export interface CollabSession {
  id: string;
  doc: Y.Doc;
  provider: WebsocketProvider;
}

export interface CollabState {
  session: CollabSession | null;
  /** The socket is open right now. Edits made while it is not are kept and sent later. */
  connected: boolean;
  /** The stored content has arrived at least once, so it is safe to show and edit. */
  synced: boolean;
}

const SESSION_ENDED = 4401;
const ACCESS_REMOVED = 4403;
const TOO_LARGE = 4413;

function serverUrl(kind: CollabKind): string {
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const service = `${kind}-service`;
  return `${protocol}//${window.location.host}/ws/${service}/api/v1/${service}/ws/${kind}`;
}

/**
 * The one connection to a shared document or room. It reconnects by itself and
 * merges whatever was typed in the meantime.
 */
export function useCollabSession(kind: CollabKind, id: string | null, email: string,
  onRemoved: () => void): CollabState {
  const [state, setState] = useState<CollabState>({ session: null, connected: false, synced: false });
  const removed = useRef(onRemoved);
  removed.current = onRemoved;

  useEffect(() => {
    if (!id) return;
    const doc = new Y.Doc();
    const provider = new WebsocketProvider(serverUrl(kind), id, doc, {
      // Everything goes through the server, which is what enforces access.
      disableBc: true,
      maxBackoffTime: 10_000,
    });
    provider.awareness.setLocalStateField('user', presenceUser(email));
    setState({ session: { id, doc, provider }, connected: false, synced: false });

    let unsent = false;
    provider.on('status', ({ status }) => {
      const { awareness } = provider;
      if (status === 'connected') {
        // The others were told that we left; a newer state brings us back at once.
        awareness.setLocalState(awareness.getLocalState());
      } else if (status === 'disconnected') {
        // Forget how recent their states were, or they stay hidden until they change.
        for (const client of [...awareness.meta.keys()]) {
          if (client !== awareness.clientID) awareness.meta.delete(client);
        }
      }
      setState((current) => ({ ...current, connected: status === 'connected' }));
    });
    provider.on('sync', (synced) => {
      if (!synced) return;
      unsent = false;
      setState((current) => ({ ...current, synced: true }));
    });
    provider.on('closed', ({ code }) => {
      if (code === SESSION_ENDED) window.dispatchEvent(new Event('editor-session-expired'));
      else if (code === ACCESS_REMOVED) {
        message.warning('Your access was removed.');
        removed.current();
      } else if (code === TOO_LARGE) {
        unsent = true;
        message.error('This content is too large. Changes are no longer being saved.', 0);
      }
    });
    doc.on('update', (_update: Uint8Array, origin: unknown) => {
      if (origin !== provider && !provider.wsconnected) unsent = true;
    });
    // Offline changes live only in this page until the connection returns.
    const warn = (event: BeforeUnloadEvent) => {
      if (unsent) event.preventDefault();
    };
    window.addEventListener('beforeunload', warn);

    return () => {
      window.removeEventListener('beforeunload', warn);
      provider.destroy();
      doc.destroy();
      // Otherwise reopening the same id would briefly hand out the closed session.
      setState({ session: null, connected: false, synced: false });
    };
  }, [kind, id, email]);

  // Never hand out the previous document's session while switching.
  if (!state.session || state.session.id !== id) {
    return { session: null, connected: false, synced: false };
  }
  return state;
}
