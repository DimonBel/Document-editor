import { create } from 'zustand';

/** Which document is open. Its content lives in the collaboration session. */
interface DocState {
  docId: string | null;
  docTitle: string | null;
  joinDoc: (docId: string, docTitle: string) => void;
  leaveDoc: () => void;
}

export const useDocStore = create<DocState>((set) => ({
  docId: null,
  docTitle: null,
  joinDoc: (docId, docTitle) => set({ docId, docTitle }),
  leaveDoc: () => set({ docId: null, docTitle: null }),
}));
