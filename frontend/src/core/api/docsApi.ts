import type { DocInfo } from '../../types';
import { requestJson } from './request';

export { ApiError } from './request';

const BASE = '/api/v1/doc-service/api/documents';

export const docsApi = {
  list: async () => (await requestJson<{ items: DocInfo[] }>(BASE)).items,
  get: (id: string) => requestJson<DocInfo>(`${BASE}/${encodeURIComponent(id)}`),
  /** HTML saved before collaboration, while nothing newer exists. */
  legacyContent: (id: string) =>
    requestJson<{ content: string | null }>(`${BASE}/${encodeURIComponent(id)}/legacy-content`),
  create: (title: string) => requestJson<DocInfo>(BASE, {
    method: 'POST',
    body: JSON.stringify({ title }),
  }),
  rename: (id: string, title: string) => requestJson<DocInfo>(`${BASE}/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify({ title }),
  }),
  remove: (id: string) => requestJson<void>(`${BASE}/${encodeURIComponent(id)}`, { method: 'DELETE' }),
};
