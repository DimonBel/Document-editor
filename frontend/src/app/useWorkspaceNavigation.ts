import { useCallback, useEffect, useRef, useState } from 'react';
import { message } from 'antd';
import { docsApi } from '../core/api/docsApi';
import { roomsApi } from '../core/api/roomsApi';
import { useDocStore } from '../store/docStore';
import { useRoomStore } from '../store/roomStore';
import type { AppSection } from './AppShell';

type AppMode = 'home' | 'room' | 'doc-cabinet' | 'doc' | 'latex';
type RootMode = Exclude<AppMode, 'doc'>;

function rootMode(state: unknown): RootMode {
  const mode = (state as { workspaceMode?: unknown } | null)?.workspaceMode;
  return mode === 'room' || mode === 'doc-cabinet' || mode === 'latex' ? mode : 'home';
}

export function useWorkspaceNavigation() {
  const [mode, setMode] = useState<AppMode>(() => rootMode(window.history.state));
  const [loading, setLoading] = useState(false);
  const roomId = useRoomStore((state) => state.roomId);
  const docId = useDocStore((state) => state.docId);
  const request = useRef(0);
  const restoring = useRef(false);

  const writeLocation = useCallback((path: string, nextMode: AppMode, replace = false) => {
    const state = { workspaceMode: nextMode };
    if (replace) window.history.replaceState(state, '', path);
    else window.history.pushState(state, '', path);
  }, []);

  const openRoot = useCallback((nextMode: RootMode, push = true) => {
    request.current += 1;
    restoring.current = false;
    setLoading(false);
    useDocStore.getState().leaveDoc();
    useRoomStore.getState().leaveRoom();
    setMode(nextMode);
    if (push) writeLocation('/', nextMode);
  }, [writeLocation]);

  const loadDocument = useCallback(async (id: string, push: boolean) => {
    const current = ++request.current;
    restoring.current = true;
    setLoading(true);
    try {
      const doc = await docsApi.get(id);
      if (request.current !== current) return;
      useRoomStore.getState().leaveRoom();
      useDocStore.getState().joinDoc(doc.id, doc.title);
      setMode('doc');
      if (push) writeLocation(`/doc/${doc.id}`, 'doc');
    } catch (error) {
      if (request.current !== current) return;
      console.error('Failed to load document:', error);
      message.error('Document not found');
      useDocStore.getState().leaveDoc();
      setMode('doc-cabinet');
      writeLocation('/', 'doc-cabinet', !push);
    } finally {
      if (request.current === current) {
        restoring.current = false;
        setLoading(false);
      }
    }
  }, [writeLocation]);

  const loadRoom = useCallback(async (id: string, push: boolean) => {
    const current = ++request.current;
    restoring.current = true;
    setLoading(true);
    try {
      const room = await roomsApi.get(id);
      if (request.current !== current) return;
      useDocStore.getState().leaveDoc();
      useRoomStore.getState().joinRoom({ roomId: room.id, roomName: room.name });
      setMode('room');
      if (push) writeLocation(`/room/${room.id}`, 'room');
    } catch {
      if (request.current !== current) return;
      message.error('Room not found');
      useRoomStore.getState().leaveRoom();
      setMode('room');
      writeLocation('/', 'room', !push);
    } finally {
      if (request.current === current) {
        restoring.current = false;
        setLoading(false);
      }
    }
  }, [writeLocation]);

  useEffect(() => {
    const applyLocation = () => {
      const path = window.location.pathname;
      const documentMatch = path.match(/^\/doc\/([a-zA-Z0-9-]+)$/);
      const roomMatch = path.match(/^\/room\/([a-zA-Z0-9-]+)$/);
      if (documentMatch) void loadDocument(documentMatch[1], false);
      else if (roomMatch) void loadRoom(roomMatch[1], false);
      else openRoot(rootMode(window.history.state), false);
    };
    applyLocation();
    window.addEventListener('popstate', applyLocation);
    return () => {
      request.current += 1;
      window.removeEventListener('popstate', applyLocation);
    };
  }, [loadDocument, loadRoom, openRoot]);

  useEffect(() => {
    if (restoring.current || loading) return;
    if (mode === 'doc-cabinet' && docId) {
      setMode('doc');
      writeLocation(`/doc/${docId}`, 'doc');
    } else if (mode === 'doc' && docId && window.location.pathname !== `/doc/${docId}`) {
      writeLocation(`/doc/${docId}`, 'doc');
    } else if (mode === 'doc' && !docId) {
      // The open document went away, for example because access was removed.
      openRoot('doc-cabinet');
    }
  }, [docId, mode, loading, writeLocation, openRoot]);

  useEffect(() => {
    if (restoring.current || loading || mode !== 'room') return;
    const path = roomId ? `/room/${roomId}` : '/';
    if (window.location.pathname !== path) writeLocation(path, 'room');
  }, [roomId, mode, loading, writeLocation]);

  const goHome = useCallback(() => openRoot('home'), [openRoot]);
  const goToCabinet = useCallback(() => openRoot('doc-cabinet'), [openRoot]);
  const goToRoomLobby = useCallback(() => openRoot('room'), [openRoot]);
  const goToLatex = useCallback(() => openRoot('latex'), [openRoot]);
  const goToDoc = useCallback((id: string) => loadDocument(id, true), [loadDocument]);

  const navigate = (section: AppSection) => {
    if (section === 'workspace' && mode !== 'home') goHome();
    else if (section === 'documents' && mode !== 'doc-cabinet') goToCabinet();
    else if (section === 'whiteboard' && mode !== 'room') goToRoomLobby();
    else if (section === 'latex' && mode !== 'latex') goToLatex();
  };
  const activeSection: AppSection = mode === 'home' ? 'workspace' : mode === 'latex' ? 'latex' : mode === 'room' ? 'whiteboard' : 'documents';

  return { mode, loading, roomId, activeSection, navigate, goHome, goToCabinet, goToRoomLobby, goToLatex, goToDoc };
}
