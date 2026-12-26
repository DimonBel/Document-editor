import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { nanoid } from 'nanoid';
import * as Y from 'yjs';
import type { CollabSession } from '../../core/collab/useCollabSession';
import { useSharedArray } from '../../core/collab/useShared';
import type { DraftResult, DrawElement, Point } from '../../types';

/** Marks this page's own changes, the only ones it can undo. */
const LOCAL = 'local-drawing';
/** How often the pointer and the unfinished shape are sent to the others. */
const PRESENCE_MS = 40;

/** The shared drawing of a room and what this person can do to it. */
export function useWhiteboard(session: CollabSession | null) {
  const shapes = useMemo(() => session?.doc.getArray<DrawElement>('shapes'), [session]);
  const elements = useSharedArray(shapes);
  const awareness = session?.provider.awareness;

  const undoRef = useRef<Y.UndoManager | null>(null);
  const [history, setHistory] = useState({ canUndo: false, canRedo: false });

  useEffect(() => {
    if (!shapes) return;
    const manager = new Y.UndoManager(shapes, { trackedOrigins: new Set([LOCAL]), captureTimeout: 0 });
    undoRef.current = manager;
    const update = () => setHistory({ canUndo: manager.canUndo(), canRedo: manager.canRedo() });
    update();
    manager.on('stack-item-added', update);
    manager.on('stack-item-popped', update);
    manager.on('stack-cleared', update);
    return () => {
      manager.destroy();
      undoRef.current = null;
    };
  }, [shapes]);

  const change = useCallback((apply: (target: Y.Array<DrawElement>) => void) => {
    shapes?.doc?.transact(() => apply(shapes), LOCAL);
  }, [shapes]);

  const addElement = useCallback((type: string, data: Record<string, unknown>) => {
    change((target) => target.push([{ ...data, id: nanoid(), type }]));
  }, [change]);

  const clear = useCallback(() => {
    change((target) => target.delete(0, target.length));
  }, [change]);

  const undo = useCallback(() => undoRef.current?.undo(), []);
  const redo = useCallback(() => undoRef.current?.redo(), []);

  // The latest pointer and draft, sent at most every PRESENCE_MS.
  const pending = useRef<Record<string, unknown>>({});
  const timer = useRef<number>();
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    timer.current = undefined;
    pending.current = {};
  }, [awareness]);

  const share = useCallback((field: 'pointer' | 'draft', value: unknown) => {
    pending.current[field] = value;
    if (timer.current !== undefined) return;
    timer.current = window.setTimeout(() => {
      timer.current = undefined;
      const changes = pending.current;
      pending.current = {};
      for (const [key, next] of Object.entries(changes)) awareness?.setLocalStateField(key, next);
    }, PRESENCE_MS);
  }, [awareness]);

  const sendCursor = useCallback((position: Point | null) => share('pointer', position), [share]);
  const sendDraft = useCallback((draft: DraftResult | null) => share('draft', draft), [share]);

  return { elements, addElement, clear, undo, redo, ...history, sendCursor, sendDraft };
}
