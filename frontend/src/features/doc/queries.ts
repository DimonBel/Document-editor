import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ApiError, docsApi } from '../../core/api/docsApi';

const DOCUMENTS = ['documents'] as const;
/** How often an open list looks for other people's changes. */
const REFRESH_MS = 8000;

export function useDocuments() {
  return useQuery({ queryKey: DOCUMENTS, queryFn: docsApi.list, refetchInterval: REFRESH_MS });
}

export function useDocument(id: string | undefined) {
  return useQuery({
    queryKey: [...DOCUMENTS, id],
    queryFn: () => docsApi.get(id as string),
    enabled: Boolean(id),
    retry: (attempts, error) => !(error instanceof ApiError && error.status === 404) && attempts < 1,
  });
}

export function useDocumentActions() {
  const client = useQueryClient();
  const refresh = () => client.invalidateQueries({ queryKey: DOCUMENTS });

  const create = useMutation({ mutationFn: docsApi.create, onSuccess: refresh });
  const rename = useMutation({
    mutationFn: ({ id, title }: { id: string; title: string }) => docsApi.rename(id, title),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: docsApi.remove,
    onSuccess: (_, id) => {
      client.removeQueries({ queryKey: [...DOCUMENTS, id] });
      return refresh();
    },
  });

  return { create: create.mutateAsync, rename: rename.mutateAsync, remove: remove.mutateAsync };
}
