import { List, Typography, Button, Spin } from 'antd';
import { TeamOutlined, ReloadOutlined } from '@ant-design/icons';
import { ItemMenu } from '../../shared/components/ItemMenu';
import type { RoomInfo } from '../../types';
import { useRoomActions, useRooms } from './queries';

const { Text } = Typography;

/** The rooms this account can open, with what can be done to each. */
export function RoomList({ onJoin }: { onJoin: (room: RoomInfo) => void }) {
  const { data: rooms = [], isPending, error, refetch } = useRooms();
  const { rename, remove } = useRoomActions();

  if (isPending) {
    return (
      <div className="room-list__status" role="status">
        <Spin />
        <Text type="secondary">Loading rooms…</Text>
      </div>
    );
  }

  if (error && rooms.length === 0) {
    return (
      <div className="room-list__status" role="alert">
        <Text type="danger">{error.message}</Text>
        <Button size="small" icon={<ReloadOutlined />} onClick={() => void refetch()}>
          Retry
        </Button>
      </div>
    );
  }

  if (!rooms.length) {
    return <Text type="secondary" className="room-list__status">No rooms yet. Create one first.</Text>;
  }

  return (
    <List
      size="small"
      dataSource={rooms}
      rowKey={(room) => room.id}
      renderItem={(room) => (
        <List.Item
          actions={[
            <Button key="join" type="link" size="small" icon={<TeamOutlined />}
              onClick={() => onJoin(room)} aria-label={`Join ${room.name}`}>
              Join
            </Button>,
            <ItemMenu
              key="menu"
              kind="room"
              name={room.name}
              onRename={(name) => rename({ id: room.id, name })}
              onDelete={room.role === 'owner' ? () => remove(room.id) : undefined}
            />,
          ]}
        >
          <List.Item.Meta
            title={<span style={{ fontWeight: 600 }}>{room.name}</span>}
            description={<span className="room-list__id">{room.id}</span>}
          />
        </List.Item>
      )}
    />
  );
}
