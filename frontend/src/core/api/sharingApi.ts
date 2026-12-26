import { requestJson } from './request';

export type ShareKind = 'document' | 'room';

export interface Member {
  user_id: string;
  email: string;
  role: 'owner' | 'member';
}

const BASE: Record<ShareKind, string> = {
  document: '/api/v1/doc-service/api/documents',
  room: '/api/v1/room-service/api/rooms',
};

function membersUrl(kind: ShareKind, id: string): string {
  return `${BASE[kind]}/${encodeURIComponent(id)}/members`;
}

export const sharingApi = {
  list: (kind: ShareKind, id: string) => requestJson<Member[]>(membersUrl(kind, id)),
  invite: (kind: ShareKind, id: string, email: string) =>
    requestJson<Member>(membersUrl(kind, id), { method: 'POST', body: JSON.stringify({ email }) }),
  remove: (kind: ShareKind, id: string, userId: string) =>
    requestJson<void>(`${membersUrl(kind, id)}/${encodeURIComponent(userId)}`, { method: 'DELETE' }),
};
