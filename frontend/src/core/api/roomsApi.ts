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
  rename: (id: string, name: string) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify({ name }),
  }),
  remove: (id: string) => requestJson<void>(`${BASE}/${encodeURIComponent(id)}`, { method: 'DELETE' }),
  commit: (roomId: string, commit: CommitInput) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(roomId)}/commits`, {
    method: 'POST',
    body: JSON.stringify(commit),
  }),
};
