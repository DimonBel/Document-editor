import { useState } from 'react';
import { Card, Input, Button, Divider, Space, Typography, message } from 'antd';
import { EnterOutlined } from '@ant-design/icons';
import { useNavigate } from 'react-router';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { roomsApi } from '../core/api/roomsApi';
import { useAccount } from '../features/account/accountContext';
import { CreateRoomForm } from '../features/room/CreateRoomForm';
import { RoomList } from '../features/room/RoomList';
import { useRoomActions } from '../features/room/queries';
import '../styles/room-selector.css';

const { Text } = Typography;

/** Choosing which board to draw on. */
export function WhiteboardLobbyPage() {
  const navigate = useNavigate();
  const { email } = useAccount();
  const { create } = useRoomActions();
  const [joinId, setJoinId] = useState('');
  const [joining, setJoining] = useState(false);
  useDocumentTitle('Whiteboard');

  const open = (id: string) => void navigate(`/room/${id}`);

  const joinById = async () => {
    const id = joinId.trim();
    if (!id) {
      message.warning('Paste a room ID');
      return;
    }
    setJoining(true);
    try {
      open((await roomsApi.get(id)).id);
    } catch {
      message.error('Room not found or server is unavailable.');
    } finally {
      setJoining(false);
    }
  };

  return (
    <div className="rs-shell">
      <div className="rs-inner">
        <header className="rs-heading">
          <h1 className="page-title">Whiteboard</h1>
          <Text type="secondary">
            Create a room or join an active one to draw together. Signed in as <strong>{email}</strong>.
          </Text>
        </header>

        <Card className="rs-card" variant="borderless">
          <div className="rs-body">
            <section className="rs-section">
              <Text className="rs-section-label">Create a room</Text>
              <CreateRoomForm createRoom={create} onCreated={(room) => open(room.id)} />
            </section>

            <section className="rs-section">
              <Text className="rs-section-label">Join by ID</Text>
              <Space.Compact style={{ width: '100%' }}>
                <Input
                  aria-label="Room ID"
                  prefix={<EnterOutlined />}
                  placeholder="Paste room ID…"
                  value={joinId}
                  onChange={(e) => setJoinId(e.target.value)}
                  onPressEnter={joinById}
                />
                <Button onClick={joinById} loading={joining}>
                  Join
                </Button>
              </Space.Compact>
            </section>

            <Divider plain className="rs-divider">Your rooms</Divider>

            <RoomList onJoin={(room) => open(room.id)} />
          </div>
        </Card>
      </div>
    </div>
  );
}
