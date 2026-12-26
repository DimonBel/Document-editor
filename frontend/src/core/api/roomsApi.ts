import type { CommitInput, RoomInfo } from '../../types';
import { requestJson } from './request';

export { ApiError } from './request';

const BASE = '/api/v1/room-service/api/rooms';

export const roomsApi = {
  list: () => requestJson<RoomInfo[]>(BASE),
  get: (id: string) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(id)}`),
  create: (name: string) => requestJson<RoomInfo>(BASE, {
    method: 'POST',
    body: JSON.stringify({ name }),
  }),
  commit: (roomId: string, commit: CommitInput) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(roomId)}/commits`, {
    method: 'POST',
    body: JSON.stringify(commit),
  }),
};
