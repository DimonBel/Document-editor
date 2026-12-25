import { Button, Input, List, Modal } from 'antd';
import type { RoomInfo } from '../../../types';

type Props = {
  showRoomModal: boolean;
  setShowRoomModal: (open: boolean) => void;
  showCommitModal: boolean;
  setShowCommitModal: (open: boolean) => void;
  roomId: string | null;
  currentRoomName: string | null;
  roomName: string;
  setRoomName: (name: string) => void;
  rooms: RoomInfo[];
  loadingRooms: boolean;
  handleLeaveRoom: () => void;
  handleCreateRoom: () => void;
  handleJoinRoom: (room: RoomInfo) => void;
  handleCommit: () => void;
  clientName: string;
  source: string;
  annotationCount: number;
};

export function LatexRoomDialogs({ showRoomModal, setShowRoomModal, showCommitModal, setShowCommitModal,
  roomId, currentRoomName, roomName, setRoomName, rooms, loadingRooms, handleLeaveRoom,
  handleCreateRoom, handleJoinRoom, handleCommit, clientName, source, annotationCount }: Props) {
  return (
    <>
      <Modal
        title="Join or Create Room"
        open={showRoomModal}
        onCancel={() => setShowRoomModal(false)}
        footer={null}
        width={500}
      >
        {roomId ? (
          <div>
            <p>You are currently in room: <strong>{currentRoomName}</strong></p>
            <Button type="primary" danger onClick={handleLeaveRoom}>Leave Room</Button>
          </div>
        ) : (
          <div>
            <div style={{ marginBottom: 16 }}>
              <Input
                aria-label="New room name"
                placeholder="New room name..."
                value={roomName}
                onChange={(e) => setRoomName(e.target.value)}
                onPressEnter={handleCreateRoom}
              />
              <Button type="primary" onClick={handleCreateRoom} style={{ marginTop: 8 }}>
                Create Room
              </Button>
            </div>
            <div style={{ borderTop: '1px solid var(--color-border)', paddingTop: 16 }}>
              <h4>Available Rooms</h4>
              <List
                loading={loadingRooms}
                dataSource={rooms}
                renderItem={(room) => (
                  <List.Item
                    actions={[<Button key="join" onClick={() => handleJoinRoom(room)}>Join</Button>]}
                  >
                    <List.Item.Meta
                      title={room.name}
                      description={room.client_count !== undefined ? `${room.client_count} collaborators` : undefined}
                    />
                  </List.Item>
                )}
              />
            </div>
          </div>
        )}
      </Modal>

      <Modal
        title="Commit Changes"
        open={showCommitModal}
        onCancel={() => setShowCommitModal(false)}
        onOk={handleCommit}
        okText="Commit"
      >
        <p>Commit all changes from <strong>{clientName}</strong></p>
        <p>LaTeX content: {source.length} characters</p>
        <p>Annotations: {annotationCount} drawings</p>
      </Modal>
    </>
  );
}
