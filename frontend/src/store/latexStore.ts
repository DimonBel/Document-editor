import { create } from 'zustand';

/** Which LaTeX room is open. Its source lives in the collaboration session. */
interface LatexState {
  roomId: string | null;
  roomName: string | null;
  joinLatexRoom: (roomId: string, roomName: string) => void;
  leaveLatexRoom: () => void;
}

export const useLatexStore = create<LatexState>((set) => ({
  roomId: null,
  roomName: null,
  joinLatexRoom: (roomId, roomName) => set({ roomId, roomName }),
  leaveLatexRoom: () => set({ roomId: null, roomName: null }),
}));
