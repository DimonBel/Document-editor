import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import { Stage, Layer, Group, Rect } from 'react-konva';
import Konva from 'konva';
import { useCanvasStore } from '../../store/canvasStore';
import { getTool } from './tools/registry';
import { renderElement } from './renderElement';
import { useDrawing } from './useDrawing';
import { LiveCursors } from '../collaboration/LiveCursors';
import { boundsOf, type BoardShape } from './geometry';
import { zoomAt, type Size, type Viewport } from './viewport';
import type { Peer } from '../../core/collab/presence';
import type { DraftResult, Point } from '../../types';
import '../../styles/whiteboard-canvas.css';

const FONT_SIZE = 18;

interface WhiteboardCanvasProps {
  elements: BoardShape[];
  peers: Peer[];
  view: Viewport;
  setView: Dispatch<SetStateAction<Viewport>>;
  onResize: (size: Size) => void;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  addElement: (type: string, data: Record<string, unknown>) => void;
  moveElement: (id: string, dx: number, dy: number) => void;
  sendCursor: (pos: Point | null) => void;
  sendDraft: (draft: DraftResult | null) => void;
}

export function WhiteboardCanvas({ elements, peers, view, setView, onResize, selectedId, onSelect,
  addElement, moveElement, sendCursor, sendDraft }: WhiteboardCanvasProps) {
  const stageRef = useRef<Konva.Stage | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Size>({ width: 0, height: 0 });
  /** Where a new text is being typed, in board coordinates. */
  const [typingAt, setTypingAt] = useState<Point | null>(null);
  const resized = useRef(onResize);
  resized.current = onResize;

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => {
      const next = { width: el.clientWidth, height: el.clientHeight };
      setSize(next);
      resized.current(next);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const { activeTool, strokeColor } = useCanvasStore();
  const selecting = activeTool === 'select';

  const { liveElement, onPointerDown, onPointerMove, onPointerUp, onPointerLeave } = useDrawing(stageRef, {
    addElement,
    sendCursor,
    sendDraft,
  });

  const press = (event: Konva.KonvaEventObject<MouseEvent | TouchEvent>) => {
    if (activeTool === 'text') {
      // Keeps the press from taking the focus away from the new field.
      event.evt.preventDefault();
      setTypingAt(stageRef.current?.getRelativePointerPosition() ?? null);
    } else if (selecting && event.target === stageRef.current) {
      onSelect(null);
    }
    onPointerDown();
  };

  // Ctrl or Cmd with the wheel zooms; the wheel alone scrolls the board.
  const wheel = (event: Konva.KonvaEventObject<WheelEvent>) => {
    event.evt.preventDefault();
    const { ctrlKey, metaKey, deltaX, deltaY } = event.evt;
    const anchor = stageRef.current?.getPointerPosition();
    if ((ctrlKey || metaKey) && anchor) {
      setView((current) => zoomAt(current, anchor, deltaY < 0 ? 1.1 : 1 / 1.1));
    } else {
      setView((current) => ({ ...current, x: current.x - deltaX, y: current.y - deltaY }));
    }
  };

  const finishText = (content: string) => {
    if (typingAt && content.trim()) {
      addElement('Text', { ...typingAt, content: content.trim(), fontSize: FONT_SIZE, color: strokeColor });
    }
    setTypingAt(null);
  };

  const others = peers.filter((peer) => !peer.isSelf);
  const selected = selecting ? elements.find((shape) => shape.id === selectedId) : undefined;
  const outline = selected && boundsOf(selected);

  return (
    <div
      ref={containerRef}
      className="canvas-root"
      style={{ cursor: getTool(activeTool).cursor }}
      role="region"
      aria-label={`Whiteboard drawing with ${elements.length} objects. The Objects button lists them and lets you add, move and delete them with the keyboard.`}
    >
      {size.width > 0 && size.height > 0 && (
        <Stage
          ref={stageRef}
          width={size.width}
          height={size.height}
          x={view.x}
          y={view.y}
          scaleX={view.scale}
          scaleY={view.scale}
          draggable={activeTool === 'hand'}
          onDragEnd={(event) => {
            // Shapes report their drags here too.
            if (event.target !== stageRef.current) return;
            const { x, y } = event.target.position();
            setView((current) => ({ ...current, x, y }));
          }}
          onWheel={wheel}
          onMouseDown={press}
          onMouseMove={onPointerMove}
          onMouseUp={onPointerUp}
          onTouchStart={press}
          onTouchMove={onPointerMove}
          onTouchEnd={onPointerUp}
          onMouseLeave={onPointerLeave}
        >
          <Layer>
            {elements.map((shape) => (
              <Group
                key={shape.id}
                x={shape.offset.x}
                y={shape.offset.y}
                draggable={selecting}
                onMouseDown={() => selecting && onSelect(shape.id)}
                onTouchStart={() => selecting && onSelect(shape.id)}
                onDragEnd={(event) => {
                  moveElement(shape.id, event.target.x() - shape.offset.x, event.target.y() - shape.offset.y);
                }}
              >
                {renderElement(shape, selecting)}
              </Group>
            ))}
            {liveElement && renderElement(liveElement)}
            {others.map(({ clientId, draft }) => draft && renderElement({ ...draft, id: `draft_${clientId}` }))}
            {outline && (
              <Rect
                x={outline.x - 6}
                y={outline.y - 6}
                width={outline.width + 12}
                height={outline.height + 12}
                stroke="#2f5d4a"
                strokeWidth={1.5 / view.scale}
                dash={[6 / view.scale, 4 / view.scale]}
                listening={false}
              />
            )}
          </Layer>

          <LiveCursors peers={others} zoom={view.scale} />
        </Stage>
      )}

      {typingAt && (
        <input
          className="canvas-text-input"
          aria-label="Text to place on the board"
          autoFocus
          maxLength={500}
          style={{
            left: typingAt.x * view.scale + view.x,
            top: typingAt.y * view.scale + view.y,
            fontSize: FONT_SIZE * view.scale,
            color: strokeColor,
          }}
          onBlur={(event) => finishText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') finishText(event.currentTarget.value);
            else if (event.key === 'Escape') setTypingAt(null);
          }}
        />
      )}
    </div>
  );
}
