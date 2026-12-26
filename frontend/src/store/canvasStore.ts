import { create } from 'zustand';
import { ToolType } from '../types';

/** The drawing tool settings. The drawing itself lives in the collaboration session. */
interface CanvasState {
  activeTool: ToolType;
  setActiveTool: (tool: ToolType) => void;
  strokeColor: string;
  fillColor: string;
  strokeWidth: number;
  setStrokeColor: (color: string) => void;
  setFillColor: (color: string) => void;
  setStrokeWidth: (width: number) => void;
}

export const useCanvasStore = create<CanvasState>((set) => ({
  activeTool: 'freehand',
  setActiveTool: (activeTool) => set({ activeTool }),
  strokeColor: '#1a1a1a',
  fillColor: 'transparent',
  strokeWidth: 4,
  setStrokeColor: (strokeColor) => set({ strokeColor }),
  setFillColor: (fillColor) => set({ fillColor }),
  setStrokeWidth: (strokeWidth) => set({ strokeWidth }),
}));
