import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { nanoid } from 'nanoid';
import * as Y from 'yjs';
import type { CollabSession } from '../../core/collab/useCollabSession';
import { useSharedArray, useSharedMap } from '../../core/collab/useShared';
import type { BoardShape } from './geometry';
import type { DraftResult, DrawElement, Point } from '../../types';

/** Marks this page's own changes, the only ones it can undo. */
const LOCAL = 'local-drawing';
/** How often the pointer and the unfinished shape are sent to the others. */
const PRESENCE_MS = 40;

/** The shared drawing of a room and what this person can do to it. */
export function useWhiteboard(session: CollabSession | null) {
  const shapes = useMemo(() => session?.doc.getArray<DrawElement>('shapes'), [session]);
  const drawn = useSharedArray(shapes);
  // Moves are kept beside the shapes: two people moving one shape at once then
  // disagree only about where it ends up, never produce a second copy.
  const offsets = useMemo(() => session?.doc.getMap<Point>('offsets'), [session]);
  const moves = useSharedMap(offsets);
  const elements = useMemo<BoardShape[]>(
    () => drawn.map((shape) => ({ ...shape, offset: moves.get(shape.id) ?? { x: 0, y: 0 } })),
    [drawn, moves],
  );
  const awareness = session?.provider.awareness;

  const undoRef = useRef<Y.UndoManager | null>(null);
  const [history, setHistory] = useState({ canUndo: false, canRedo: false });

  useEffect(() => {
    if (!shapes || !offsets) return;
    const manager = new Y.UndoManager([shapes, offsets], { trackedOrigins: new Set([LOCAL]), captureTimeout: 0 });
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
  }, [shapes, offsets]);

  const change = useCallback((apply: (target: Y.Array<DrawElement>) => void) => {
    shapes?.doc?.transact(() => apply(shapes), LOCAL);
  }, [shapes]);

  const addElement = useCallback((type: string, data: Record<string, unknown>) => {
    const id = nanoid();
    change((target) => target.push([{ ...data, id, type }]));
    return id;
  }, [change]);

  const removeElement = useCallback((id: string) => {
    change((target) => {
      const index = target.toArray().findIndex((shape) => shape.id === id);
      if (index < 0) return;
      target.delete(index, 1);
      offsets?.delete(id);
    });
  }, [change, offsets]);

  const moveElement = useCallback((id: string, dx: number, dy: number) => {
    change(() => {
      const from = offsets?.get(id) ?? { x: 0, y: 0 };
      offsets?.set(id, { x: from.x + dx, y: from.y + dy });
    });
  }, [change, offsets]);

  const clear = useCallback(() => {
    change((target) => {
      target.delete(0, target.length);
      offsets?.clear();
    });
  }, [change, offsets]);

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

  return { elements, addElement, removeElement, moveElement, clear, undo, redo, ...history, sendCursor, sendDraft };
}
