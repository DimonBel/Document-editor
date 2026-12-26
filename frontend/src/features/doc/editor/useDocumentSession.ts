import { useEffect, useRef, type RefObject } from 'react';
import DOMPurify from 'dompurify';
import { connectEditorSocket, readEditorOperation, sendEditorOperation } from '../../../core/ws/serviceSocket';
import { handleFinalClose } from '../../../core/ws/socketClose';
import { useDocStore } from '../../../store/docStore';

function sanitizeHtml(html: string): string {
  return DOMPurify.sanitize(html, {
    ALLOWED_TAGS: [
      'b', 'strong', 'i', 'em', 'u', 'p', 'br', 'div', 'span',
      'h1', 'h2', 'h3', 'h4',
    ],
    ALLOWED_ATTR: [],
  });
}

export function useDocumentSession(editorRef: RefObject<HTMLDivElement>) {
  const { docId, clientId, content, setContent } = useDocStore();
  const wsRef = useRef<WebSocket | null>(null);
  const contentRef = useRef(content);
  const saveTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const reconnectTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingContentRef = useRef<string | null>(null);
  const snapshotReadyRef = useRef(false);

  useEffect(() => {
    contentRef.current = content;
  }, [content]);

  useEffect(() => {
    if (editorRef.current) editorRef.current.innerHTML = '';
    contentRef.current = '';
  }, [docId, editorRef]);

  useEffect(() => {
    if (!docId) return;

    let ws: WebSocket;
    let isMounted = true;
    const connect = () => {
      try {
        snapshotReadyRef.current = false;
        ws = connectEditorSocket('doc', docId);
        wsRef.current = ws;
        ws.onopen = () => {
          if (isMounted) useDocStore.getState().setConnected(true);
        };
        ws.onmessage = (event) => {
          if (!isMounted) return;
          const data = readEditorOperation(event.data);
          if (data?.type === 'doc_snapshot' && typeof data.content === 'string') {
            snapshotReadyRef.current = true;
            if (pendingContentRef.current !== null) {
              sendEditorOperation(ws, {
                type: 'doc_content_update', senderId: clientId, content: pendingContentRef.current,
              });
              pendingContentRef.current = null;
            } else {
              const safeContent = sanitizeHtml(data.content);
              if (editorRef.current) editorRef.current.innerHTML = safeContent;
              contentRef.current = safeContent;
              setContent(safeContent);
            }
            return;
          }
          if (data?.type !== 'doc_content_update' || data.senderId === clientId
            || typeof data.content !== 'string') return;
          const safeContent = sanitizeHtml(data.content);
          if (editorRef.current) editorRef.current.innerHTML = safeContent;
          if (pendingContentRef.current !== null) pendingContentRef.current = safeContent;
          contentRef.current = data.content;
          setContent(data.content);
        };
        ws.onclose = (event) => {
          if (!isMounted) return;
          useDocStore.getState().setConnected(false);
          if (handleFinalClose(event, () => useDocStore.getState().leaveDoc())) return;
          reconnectTimeoutRef.current = setTimeout(() => {
            if (isMounted) connect();
          }, 2000);
        };
        ws.onerror = () => ws.close();
      } catch (error) {
        console.error('WebSocket error:', error);
      }
    };

    connect();
    return () => {
      isMounted = false;
      if (reconnectTimeoutRef.current) clearTimeout(reconnectTimeoutRef.current);
      if (saveTimeoutRef.current) clearTimeout(saveTimeoutRef.current);
      if (pendingContentRef.current !== null && ws?.readyState === WebSocket.OPEN) {
        sendEditorOperation(ws, {
          type: 'doc_content_update', senderId: clientId, content: pendingContentRef.current,
        });
      }
      pendingContentRef.current = null;
      saveTimeoutRef.current = null;
      if (ws) ws.close();
      if (wsRef.current === ws) wsRef.current = null;
    };
  }, [docId, clientId, setContent, editorRef]);

  const handleInput = () => {
    const newContent = editorRef.current?.innerHTML;
    if (newContent === undefined || newContent === contentRef.current) return;
    contentRef.current = newContent;
    setContent(newContent);
    pendingContentRef.current = newContent;
    if (saveTimeoutRef.current) clearTimeout(saveTimeoutRef.current);
    saveTimeoutRef.current = setTimeout(() => {
      if (wsRef.current?.readyState === WebSocket.OPEN && snapshotReadyRef.current && pendingContentRef.current !== null) {
        sendEditorOperation(wsRef.current, {
          type: 'doc_content_update', senderId: clientId, content: pendingContentRef.current,
        });
        pendingContentRef.current = null;
      }
      saveTimeoutRef.current = null;
    }, 1000);
  };

  return { handleInput };
}
