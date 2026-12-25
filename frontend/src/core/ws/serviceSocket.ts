type EditorSocket = 'room' | 'doc';

export function connectEditorSocket(kind: EditorSocket, id: string): WebSocket {
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const service = `${kind}-service`;
  const path = `/ws/${service}/api/v1/${service}/ws/${kind}/${encodeURIComponent(id)}`;
  return new WebSocket(`${protocol}//${window.location.host}${path}`);
}

export function sendEditorOperation(socket: WebSocket, op: object): void {
  socket.send(JSON.stringify({ type: 'op', op }));
}

export function readEditorOperation(data: unknown): Record<string, unknown> | null {
  if (typeof data !== 'string') return null;
  try {
    const frame = JSON.parse(data);
    if (frame?.type !== 'op' || !frame.op || typeof frame.op.type !== 'string') return null;
    return frame.op;
  } catch {
    return null;
  }
}
