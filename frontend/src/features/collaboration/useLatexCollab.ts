import { connectEditorSocket, readEditorOperation, sendEditorOperation } from '../../core/ws/serviceSocket';
import { useEffect, useRef, useCallback } from 'react';
import { handleFinalClose } from '../../core/ws/socketClose';
import { useLatexStore } from '../../store/latexStore';

export function useLatexCollab(onSourceChange?: (source: string) => void) {
  const { roomId, clientId, setConnected, remoteUsers } = useLatexStore();
  const wsRef = useRef<WebSocket | null>(null);
  const sourceDebounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const reconnectTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (!roomId) return;

    let isMounted = true;

    const connect = () => {
      try {
        const ws = connectEditorSocket('room', roomId);
        wsRef.current = ws;

        ws.onopen = () => {
          if (!isMounted) return;
          setConnected(true);
        };

        ws.onmessage = (evt) => {
          if (!isMounted) return;
          const update = readEditorOperation(evt.data);
          if (update?.type === 'latex_source' && update.senderId !== clientId
            && typeof update.source === 'string') {
            onSourceChange?.(update.source);
          }
        };

        ws.onclose = (event) => {
          if (!isMounted) return;
          setConnected(false);
          if (handleFinalClose(event, () => useLatexStore.getState().leaveLatexRoom())) return;
          reconnectTimeoutRef.current = setTimeout(() => {
            if (isMounted && roomId) {
              connect();
            }
          }, 2000);
        };

        ws.onerror = () => {
          ws.close();
        };
      } catch (e) {
        console.error('WebSocket error:', e);
      }
    };

    connect();

    return () => {
      isMounted = false;
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
      if (sourceDebounceRef.current) {
        clearTimeout(sourceDebounceRef.current);
      }
      if (wsRef.current) {
        wsRef.current.close();
      }
    };
  }, [roomId, clientId, setConnected, onSourceChange]);

  const sendSourceUpdate = useCallback((source: string) => {
    if (sourceDebounceRef.current) {
      clearTimeout(sourceDebounceRef.current);
    }
    sourceDebounceRef.current = setTimeout(() => {
      if (wsRef.current && wsRef.current.readyState === WebSocket.OPEN) {
        sendEditorOperation(wsRef.current, {
          type: 'latex_source',
          senderId: clientId,
          source,
        });
      }
    }, 300);
  }, [clientId]);

  return { sendSourceUpdate, remoteUsers };
}