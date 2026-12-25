import type { RoomInfo } from '../../types';
import { requestJson } from './request';
import type { CommitEntry } from '../../store/latexStore';

export { ApiError } from './request';

const BASE = '/api/v1/room-service/api/rooms';

export const roomsApi = {
  list: () => requestJson<RoomInfo[]>(BASE),
  get: (id: string) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(id)}`),
  create: (name: string, createdBy: string) => requestJson<RoomInfo>(BASE, {
    method: 'POST',
    body: JSON.stringify({ name, created_by: createdBy }),
  }),
  commit: (roomId: string, commit: CommitEntry) => requestJson<RoomInfo>(`${BASE}/${encodeURIComponent(roomId)}/commits`, {
    method: 'POST',
    body: JSON.stringify(commit),
  }),
};
