import { useEffect, useState } from 'react';
import type { Awareness } from 'y-protocols/awareness';
import type { DrawElement, Point } from '../../types';

export interface PresenceUser {
  name: string;
  color: string;
  /** The same colour, see-through, for text selections. */
  colorLight: string;
}

export interface Peer {
  clientId: number;
  isSelf: boolean;
  user: PresenceUser;
  /** Pointer position on a whiteboard. The field "cursor" belongs to the text editors. */
  pointer?: Point;
  /** The shape being drawn right now. */
  draft?: DrawElement;
}

// Each colour keeps white text readable.
const COLORS = ['#1d4ed8', '#b91c1c', '#047857', '#b45309', '#6d28d9', '#0f766e', '#c2410c', '#be185d'];

function hash(value: string): number {
  let result = 0;
  for (let i = 0; i < value.length; i++) result = (Math.imul(31, result) + value.charCodeAt(i)) | 0;
  return Math.abs(result);
}

/** How the signed-in account appears to the others. */
export function presenceUser(email: string): PresenceUser {
  const color = COLORS[hash(email) % COLORS.length];
  return { name: email.split('@')[0], color, colorLight: `${color}33` };
}

function readPeers(awareness: Awareness): Peer[] {
  const peers: Peer[] = [];
  for (const [clientId, state] of awareness.getStates()) {
    if (!state.user) continue;
    peers.push({
      clientId,
      isSelf: clientId === awareness.clientID,
      user: state.user as PresenceUser,
      pointer: state.pointer as Point | undefined,
      draft: state.draft as DrawElement | undefined,
    });
  }
  return peers;
}

/** Everyone in the session, including this page. */
export function usePeers(awareness: Awareness | undefined): Peer[] {
  const [peers, setPeers] = useState<Peer[]>([]);

  useEffect(() => {
    if (!awareness) {
      setPeers([]);
      return;
    }
    const update = () => setPeers(readPeers(awareness));
    update();
    awareness.on('change', update);
    return () => awareness.off('change', update);
  }, [awareness]);

  return peers;
}
