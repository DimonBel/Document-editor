import { Avatar, Tooltip } from 'antd';
import type { Peer } from '../../core/collab/presence';
import '../../styles/users-list.css';

export function UsersList({ peers }: { peers: Peer[] }) {
  if (!peers.length) return null;

  return (
    <aside className="users-list" aria-label="Online users">
      {peers.map(({ clientId, isSelf, user }) => {
        const label = isSelf ? `${user.name} (you)` : user.name;
        return (
          <Tooltip key={clientId} title={label} placement="left">
            <Avatar
              className={`user-avatar${isSelf ? ' user-avatar--me' : ''}`}
              style={{ backgroundColor: user.color }}
              size={34}
            >
              <span role="img" aria-label={label}>{user.name.charAt(0).toUpperCase()}</span>
            </Avatar>
          </Tooltip>
        );
      })}
    </aside>
  );
}
