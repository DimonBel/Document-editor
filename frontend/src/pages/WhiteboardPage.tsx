import { useCallback, useEffect, useState } from 'react';
import { Button, message, Spin, Tooltip } from 'antd';
import { LogoutOutlined, ShareAltOutlined } from '@ant-design/icons';
import { useNavigate, useParams } from 'react-router';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { ApiError } from '../core/api/roomsApi';
import { usePeers } from '../core/collab/presence';
import { useCollabSession } from '../core/collab/useCollabSession';
import { useAccount } from '../features/account/accountContext';
import { boundsOfAll } from '../features/canvas/geometry';
import { ObjectsPanel } from '../features/canvas/ObjectsPanel';
import { useSelectionKeys } from '../features/canvas/useSelectionKeys';
import { useWhiteboard } from '../features/canvas/useWhiteboard';
import { fit, HOME, zoomAt, type Size } from '../features/canvas/viewport';
import { WhiteboardCanvas } from '../features/canvas/WhiteboardCanvas';
import { ZoomControls } from '../features/canvas/ZoomControls';
import { useRoom, useRoomActions } from '../features/room/queries';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { Toolbar } from '../features/toolbar/Toolbar';
import { ErrorBoundary } from '../shared/components/ErrorBoundary';
import { ItemMenu } from '../shared/components/ItemMenu';
import { PeerAvatars } from '../shared/components/PeerAvatars';
import { StatusBadge } from '../shared/components/StatusBadge';
import { useCanvasStore } from '../store/canvasStore';
import '../styles/whiteboard.css';

export function WhiteboardPage() {
  const { roomId = '' } = useParams();
  const navigate = useNavigate();
  const { email } = useAccount();
  const { data: room, error } = useRoom(roomId);
  const { rename, remove } = useRoomActions();
  const leave = useCallback(() => void navigate('/whiteboard', { replace: true }), [navigate]);
  const collab = useCollabSession('room', roomId, email, leave);
  const { session, synced } = collab;
  const peers = usePeers(session?.provider.awareness);
  const board = useWhiteboard(synced ? session : null);
  const { setActiveTool, strokeColor, fillColor } = useCanvasStore();

  const [shareOpen, setShareOpen] = useState(false);
  const [objectsOpen, setObjectsOpen] = useState(false);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [view, setView] = useState(HOME);
  const [size, setSize] = useState<Size>({ width: 0, height: 0 });
  const name = room?.name ?? 'Room';
  useDocumentTitle(name);

  useEffect(() => {
    if (error instanceof ApiError && error.status === 404) {
      message.error('Room not found');
      leave();
    }
  }, [error, leave]);

  // Another board: nothing selected, and look at its beginning.
  useEffect(() => {
    setSelectedId(null);
    setView(HOME);
  }, [roomId]);

  const deselect = useCallback(() => setSelectedId(null), []);
  useSelectionKeys(selectedId, { move: board.moveElement, remove: board.removeElement, clear: deselect });

  const select = (id: string) => {
    setActiveTool('select');
    setSelectedId(id);
  };

  /** Adds a shape in the middle of what is on screen. */
  const addShape = (kind: 'Rectangle' | 'Ellipse' | 'Text', content?: string) => {
    const x = (size.width / 2 - view.x) / view.scale;
    const y = (size.height / 2 - view.y) / view.scale;
    const color = strokeColor;
    const fill = fillColor;
    if (kind === 'Rectangle') select(board.addElement(kind, { x: x - 60, y: y - 40, w: 120, h: 80, color, fill }));
    else if (kind === 'Ellipse') select(board.addElement(kind, { x, y, rx: 60, ry: 40, color, fill }));
    else select(board.addElement(kind, { x, y, content, fontSize: 18, color }));
  };

  return (
    <div className="wb-page">
      <header className="wb-header">
        <div className="wb-header__title">
          <span className="wb-header__breadcrumb">Whiteboard</span>
          <span className="wb-header__sep" aria-hidden>/</span>
          <h1 className="wb-header__room">{name}</h1>
          {room && (
            <ItemMenu
              kind="room"
              name={room.name}
              onRename={(next) => rename({ id: room.id, name: next })}
              onDelete={room.role === 'owner' ? async () => {
                await remove(room.id);
                leave();
              } : undefined}
            />
          )}
        </div>

        <div className="wb-header__actions">
          <StatusBadge state={collab} />
          <PeerAvatars peers={peers} />
          <Tooltip title="Invite people">
            <Button
              type="primary"
              icon={<ShareAltOutlined />}
              onClick={() => setShareOpen(true)}
              aria-label="Share room"
            >
              <span className="wb-header__action-text">Share room</span>
            </Button>
          </Tooltip>
          <Tooltip title="Leave room">
            <Button
              icon={<LogoutOutlined />}
              onClick={leave}
              aria-label="Leave room"
            >
              <span className="wb-header__action-text">Leave room</span>
            </Button>
          </Tooltip>
        </div>
      </header>

      <ShareDialog kind="room" id={roomId} open={shareOpen} onClose={() => setShareOpen(false)} />

      <div className="wb-stage">
        <Toolbar
          canUndo={board.canUndo}
          canRedo={board.canRedo}
          canClear={board.elements.length > 0}
          onUndo={board.undo}
          onRedo={board.redo}
          onClear={board.clear}
          onShowObjects={() => setObjectsOpen(true)}
        />
        <ErrorBoundary>
          {synced
            ? (
              <WhiteboardCanvas
                elements={board.elements}
                peers={peers}
                view={view}
                setView={setView}
                onResize={setSize}
                selectedId={selectedId}
                onSelect={setSelectedId}
                addElement={board.addElement}
                moveElement={board.moveElement}
                sendCursor={board.sendCursor}
                sendDraft={board.sendDraft}
              />
            )
            : <Spin className="wb-stage__loading" aria-label="Loading board" />}
        </ErrorBoundary>
        <ZoomControls
          scale={view.scale}
          onZoom={(factor) => setView((current) => zoomAt(current, { x: size.width / 2, y: size.height / 2 }, factor))}
          onReset={() => setView(HOME)}
          onFit={() => setView(fit(boundsOfAll(board.elements), size))}
        />
      </div>

      <ObjectsPanel
        open={objectsOpen}
        onClose={() => setObjectsOpen(false)}
        elements={board.elements}
        selectedId={selectedId}
        onSelect={select}
        onAdd={addShape}
        onMove={board.moveElement}
        onRemove={board.removeElement}
      />
    </div>
  );
}
