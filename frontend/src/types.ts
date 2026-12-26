export interface DocInfo {
  id: string;
  title: string;
  role?: 'owner' | 'member';
  created_at?: string;
  client_count?: number;
}

export interface RoomInfo {
  id: string;
  name: string;
  created_at?: string;
  client_count?: number;
  latex_source?: string | null;
  commits?: CommitEntry[];
}

export interface CommitInput {
  id: string;
  timestamp: number;
  latexContent: string;
  annotationCount: number;
}

export interface CommitEntry extends CommitInput {
  /** Set by the server from the signed-in account. */
  author: string;
}

export interface DrawElement {
  id: string;
  type: string;
  [key: string]: unknown;
}

export type ToolType = 'freehand' | 'rectangle' | 'ellipse' | 'text' | 'eraser';

export interface Point {
  x: number;
  y: number;
}

export interface ToolContext {
  pos: Point;
  strokeColor: string;
  fillColor: string;
  strokeWidth: number;
  addElement: (type: string, data: Record<string, unknown>) => void;
}

export interface DraftResult {
  type: string;
  [key: string]: unknown;
}

export interface Tool {
  onStart: (ctx: ToolContext) => DraftResult | null;
  onMove: (ctx: { draft: DraftResult; pos: Point }) => DraftResult | null;
  onCommit: (ctx: { draft: DraftResult; addElement: (type: string, data: Record<string, unknown>) => void }) => DraftResult | null;
  cursor: string;
}
