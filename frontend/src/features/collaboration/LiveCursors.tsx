import { Layer, Group, Circle, Text } from 'react-konva';
import type { Peer } from '../../core/collab/presence';

export function LiveCursors({ peers }: { peers: Peer[] }) {
  return (
    <Layer listening={false}>
      {peers.map(({ clientId, user, pointer }) => pointer && (
        <Group key={clientId} x={pointer.x} y={pointer.y}>
          <Circle radius={6} fill={user.color} opacity={0.9} />
          <Text text={user.name} x={10} y={-9} fontSize={12} fill={user.color} fontStyle="bold" />
        </Group>
      ))}
    </Layer>
  );
}
