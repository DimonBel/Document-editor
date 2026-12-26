import { useEffect, useRef, useState } from 'react';
import { Stage, Layer } from 'react-konva';
import { useCanvasStore } from '../../store/canvasStore';
import { getTool } from './tools/registry';
import { renderElement } from './renderElement';
import { useDrawing } from './useDrawing';
import { LiveCursors } from '../collaboration/LiveCursors';
import type { Peer } from '../../core/collab/presence';
import type { DraftResult, DrawElement, Point } from '../../types';
import Konva from 'konva';
import '../../styles/whiteboard-canvas.css';

interface WhiteboardCanvasProps {
  elements: DrawElement[];
  peers: Peer[];
  addElement: (type: string, data: Record<string, unknown>) => void;
  sendCursor: (pos: Point | null) => void;
  sendDraft: (draft: DraftResult | null) => void;
}

export function WhiteboardCanvas({ elements, peers, addElement, sendCursor, sendDraft }: WhiteboardCanvasProps) {
  const stageRef = useRef<Konva.Stage | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => setSize({ width: el.clientWidth, height: el.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const { activeTool } = useCanvasStore();

  const { liveElement, onPointerDown, onPointerMove, onPointerUp, onPointerLeave } = useDrawing(stageRef, {
    addElement,
    sendCursor,
    sendDraft,
  });

  const cursor = getTool(activeTool).cursor;

  const others = peers.filter((peer) => !peer.isSelf);

  return (
    <div ref={containerRef} className="canvas-root" style={{ cursor }}>
      {size.width > 0 && size.height > 0 && (
        <Stage
          ref={stageRef}
          width={size.width}
          height={size.height}
          onMouseDown={onPointerDown}
          onMouseMove={onPointerMove}
          onMouseUp={onPointerUp}
          onTouchStart={onPointerDown}
          onTouchMove={onPointerMove}
          onTouchEnd={onPointerUp}
          onMouseLeave={onPointerLeave}
        >
          <Layer>
            {elements.map((el) => renderElement(el))}
            {liveElement && renderElement(liveElement)}
            {others.map(({ clientId, draft }) => draft && renderElement({ ...draft, id: `draft_${clientId}` }))}
          </Layer>

          <LiveCursors peers={others} />
        </Stage>
      )}
    </div>
  );
}