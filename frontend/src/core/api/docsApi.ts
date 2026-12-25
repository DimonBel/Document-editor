import type { DocInfo } from '../../types';
import { requestJson } from './request';

export { ApiError } from './request';

const BASE = '/api/v1/doc-service/api/documents';

export const docsApi = {
  list: async () => (await requestJson<{ items: DocInfo[] }>(BASE)).items,
  get: (id: string) => requestJson<DocInfo>(`${BASE}/${encodeURIComponent(id)}`),
  create: (title: string) => requestJson<DocInfo>(BASE, {
    method: 'POST',
    body: JSON.stringify({ title }),
  }),
};
