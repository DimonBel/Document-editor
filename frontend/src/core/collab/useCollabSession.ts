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
  /** The service has answered on the current connection. Edits made otherwise are sent later. */
  connected: boolean;
  /** The stored content has arrived at least once, so it is safe to show and edit. */
  synced: boolean;
  /** Whether the server has confirmed that it stored every change made here. */
  save: SaveState;
}

/** `pending` changes live only in this page; `rejected` ones are never stored. */
export type SaveState = 'saved' | 'pending' | 'rejected';

/** The server's message for "stored", one for each update or sync reply sent. */
const SAVED_MESSAGE = 100;

const NO_SESSION: CollabState = { session: null, connected: false, synced: false, save: 'saved' };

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
  const [state, setState] = useState<CollabState>(NO_SESSION);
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
    setState({ ...NO_SESSION, session: { id, doc, provider } });

    // Count what was sent over this connection against what was confirmed.
    let sent = 0;
    let stored = 0;
    let save: SaveState = 'saved';
    const setSave = (next: SaveState) => {
      if (save === next || save === 'rejected') return;
      save = next;
      setState((current) => ({ ...current, save }));
    };
    provider.messageHandlers[SAVED_MESSAGE] = () => {
      stored += 1;
      if (stored >= sent) setSave('saved');
    };
    provider.on('status', ({ status }) => {
      const { awareness } = provider;
      if (status === 'connected') {
        // The first thing sent is the reply that carries any offline changes.
        sent = 1;
        stored = 0;
        // The others were told that we left; a newer state brings us back at once.
        awareness.setLocalState(awareness.getLocalState());
      } else if (status === 'disconnected') {
        // Forget how recent their states were, or they stay hidden until they change.
        for (const client of [...awareness.meta.keys()]) {
          if (client !== awareness.clientID) awareness.meta.delete(client);
        }
      }
      // An open socket only reaches the gateway, so wait for the service to answer.
      if (status !== 'connected') setState((current) => ({ ...current, connected: false }));
    });
    provider.on('sync', (answered) => {
      if (!answered) return;
      setState((current) => ({ ...current, connected: true, synced: true }));
    });
    provider.on('closed', ({ code }) => {
      if (code === SESSION_ENDED) window.dispatchEvent(new Event('editor-session-expired'));
      else if (code === ACCESS_REMOVED) {
        message.warning('Your access was removed.');
        removed.current();
      } else if (code === TOO_LARGE) {
        setSave('rejected');
        message.error('This content is too large. Changes are no longer being saved.', 0);
      }
    });
    doc.on('update', (_update: Uint8Array, origin: unknown) => {
      if (origin === provider) return;
      if (provider.wsconnected) sent += 1;
      setSave('pending');
    });
    // Changes that are not stored yet live only in this page.
    const warn = (event: BeforeUnloadEvent) => {
      if (save !== 'saved') event.preventDefault();
    };
    window.addEventListener('beforeunload', warn);

    return () => {
      window.removeEventListener('beforeunload', warn);
      provider.destroy();
      doc.destroy();
      // Otherwise reopening the same id would briefly hand out the closed session.
      setState(NO_SESSION);
    };
  }, [kind, id, email]);

  // Never hand out the previous document's session while switching.
  if (!state.session || state.session.id !== id) return NO_SESSION;
  return state;
}
