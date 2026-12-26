import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ApiError, roomsApi } from '../../core/api/roomsApi';
import type { CommitInput } from '../../types';

const ROOMS = ['rooms'] as const;
const REFRESH_MS = 6000;

export function useRooms(enabled = true) {
  return useQuery({ queryKey: ROOMS, queryFn: roomsApi.list, enabled, refetchInterval: REFRESH_MS });
}

/** One room with its history, which the list does not carry. */
export function useRoom(id: string | undefined) {
  return useQuery({
    queryKey: [...ROOMS, id],
    queryFn: () => roomsApi.get(id as string),
    enabled: Boolean(id),
    retry: (attempts, error) => !(error instanceof ApiError && error.status === 404) && attempts < 1,
  });
}

export function useRoomActions() {
  const client = useQueryClient();
  const refresh = () => client.invalidateQueries({ queryKey: ROOMS });

  const create = useMutation({ mutationFn: roomsApi.create, onSuccess: refresh });
  const rename = useMutation({
    mutationFn: ({ id, name }: { id: string; name: string }) => roomsApi.rename(id, name),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: roomsApi.remove,
    onSuccess: (_, id) => {
      client.removeQueries({ queryKey: [...ROOMS, id] });
      return refresh();
    },
  });
  const commit = useMutation({
    mutationFn: ({ roomId, input }: { roomId: string; input: CommitInput }) => roomsApi.commit(roomId, input),
    onSuccess: refresh,
  });

  return {
    create: create.mutateAsync,
    rename: rename.mutateAsync,
    remove: remove.mutateAsync,
    commit: commit.mutateAsync,
  };
}
