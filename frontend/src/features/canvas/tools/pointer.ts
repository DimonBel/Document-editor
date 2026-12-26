import { Tool } from '../../../types';

const noShape = {
  onStart: () => null,
  onMove: ({ draft }: Parameters<Tool['onMove']>[0]) => draft,
  onCommit: () => null,
};

/** Picking and dragging shapes; the canvas handles both. */
export const SelectTool: Tool = { cursor: 'default', ...noShape };
/** Dragging the board itself. */
export const HandTool: Tool = { cursor: 'grab', ...noShape };
