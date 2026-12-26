import { Avatar, Tooltip } from 'antd';
import type { Peer } from '../../core/collab/presence';

/** Who is here right now. */
export function PeerAvatars({ peers }: { peers: Peer[] }) {
  return (
    <Avatar.Group max={{ count: 5 }} size={30} aria-label="People here now">
      {peers.map(({ clientId, isSelf, user }) => {
        const label = isSelf ? `${user.name} (you)` : user.name;
        return (
          <Tooltip key={clientId} title={label}>
            <Avatar style={{ backgroundColor: user.color }}>
              <span role="img" aria-label={label}>{user.name.charAt(0).toUpperCase()}</span>
            </Avatar>
          </Tooltip>
        );
      })}
    </Avatar.Group>
  );
}
