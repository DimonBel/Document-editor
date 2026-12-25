import { Button, Tooltip, message } from 'antd';
import { LogoutOutlined, ShareAltOutlined } from '@ant-design/icons';
import { useRoomStore } from '../store/roomStore';
import { useCollaboration } from '../features/collaboration/useCollaboration';
import { WhiteboardCanvas } from '../features/canvas/WhiteboardCanvas';
import { Toolbar } from '../features/toolbar/Toolbar';
import { UsersList } from '../features/collaboration/UsersList';
import { StatusBadge } from '../shared/components/StatusBadge';
import { ErrorBoundary } from '../shared/components/ErrorBoundary';
import '../styles/whiteboard.css';

export function WhiteboardPage() {
  const { roomId, roomName, connected, leaveRoom } = useRoomStore();

  const { addElement, sendCursor, sendPreview } = useCollaboration();

  const connectionStatus = connected ? 'connected' : 'reconnecting';

  const shareRoom = () => {
    const url = `${window.location.origin}/room/${roomId}`;
    navigator.clipboard.writeText(url).then(() => {
      message.success('Room link copied! Share it so others can join.');
    });
  };

  return (
    <div className="wb-page">
      <header className="wb-header">
        <div className="wb-header__title">
          <span className="wb-header__breadcrumb">Whiteboard</span>
          <span className="wb-header__sep" aria-hidden>/</span>
          <span className="wb-header__room">{roomName}</span>
        </div>

        <div className="wb-header__actions">
          <StatusBadge status={connectionStatus} />
          <Tooltip title="Copy room link">
            <Button
              type="primary"
              icon={<ShareAltOutlined />}
              onClick={shareRoom}
              aria-label="Share room"
            >
              <span className="wb-header__action-text">Share room</span>
            </Button>
          </Tooltip>
          <Tooltip title="Leave room">
            <Button
              icon={<LogoutOutlined />}
              onClick={leaveRoom}
              aria-label="Leave room"
            >
              <span className="wb-header__action-text">Leave room</span>
            </Button>
          </Tooltip>
        </div>
      </header>

      <div className="wb-stage">
        <Toolbar />
        <UsersList />
        <ErrorBoundary>
          <WhiteboardCanvas addElement={addElement} sendCursor={sendCursor} sendPreview={sendPreview} />
        </ErrorBoundary>
      </div>
    </div>
  );
}
