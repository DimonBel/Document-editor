import { RefObject } from 'react';
import { useRef, useCallback, useState } from 'react';
import { useCanvasStore } from '../../store/canvasStore';
import { getTool } from './tools/registry';
import { DraftResult, Point, DrawElement } from '../../types';
import Konva from 'konva';

interface UseDrawingProps {
  addElement: (type: string, data: Record<string, unknown>) => void;
  sendCursor: (pos: Point | null) => void;
  sendDraft: (draft: DraftResult | null) => void;
}

export function useDrawing(
  stageRef: RefObject<Konva.Stage | null>,
  { addElement, sendCursor, sendDraft }: UseDrawingProps
) {
  const draftRef = useRef<DraftResult | null>(null);

  /** The shape under the pointer, not yet part of the drawing. */
  const [liveElement, setLiveElement] = useState<DrawElement | null>(null);
  const { activeTool, strokeColor, fillColor, strokeWidth } = useCanvasStore();

  const getPointerPos = useCallback(
    (): Point => stageRef.current?.getRelativePointerPosition() ?? { x: 0, y: 0 },
    [stageRef],
  );

  const onPointerDown = useCallback(() => {
    const pos = getPointerPos();
    const tool = getTool(activeTool);

    const draft = tool.onStart({ pos, strokeColor, fillColor, strokeWidth });
    draftRef.current = draft;
    if (draft) setLiveElement({ ...draft, id: '__live__' } as DrawElement);
  }, [activeTool, strokeColor, fillColor, strokeWidth, getPointerPos]);

  const onPointerMove = useCallback(() => {
    const pos = getPointerPos();
    sendCursor(pos);

    if (!draftRef.current) return;
    const tool = getTool(activeTool);
    const updated = tool.onMove({ draft: draftRef.current, pos });
    draftRef.current = updated;
    if (updated) {
      setLiveElement({ ...updated, id: '__live__' } as DrawElement);
      sendDraft(updated);
    }
  }, [activeTool, sendCursor, sendDraft, getPointerPos]);

  const onPointerUp = useCallback(() => {
    if (!draftRef.current) return;

    const tool = getTool(activeTool);
    const result = tool.onCommit({ draft: draftRef.current });

    if (result) {
      const { type, ...data } = result;
      addElement(type, data);
    }

    draftRef.current = null;
    setLiveElement(null);
    sendDraft(null);
  }, [activeTool, addElement, sendDraft]);

  const onPointerLeave = useCallback(() => {
    onPointerUp();
    sendCursor(null);
  }, [onPointerUp, sendCursor]);

  return { liveElement, onPointerDown, onPointerMove, onPointerUp, onPointerLeave };
}