import { create } from 'zustand';

/** Which whiteboard room is open. Its drawing lives in the collaboration session. */
interface RoomState {
  roomId: string | null;
  roomName: string | null;
  joinRoom: (room: { roomId: string; roomName: string }) => void;
  leaveRoom: () => void;
}

export const useRoomStore = create<RoomState>((set) => ({
  roomId: null,
  roomName: null,
  joinRoom: ({ roomId, roomName }) => set({ roomId, roomName }),
  leaveRoom: () => set({ roomId: null, roomName: null }),
}));
