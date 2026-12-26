import { Tool } from '../../../types';

/** The canvas itself opens a field where the text is typed. */
export const TextTool: Tool = {
  cursor: 'text',
  onStart: () => null,
  onMove: ({ draft }) => draft,
  onCommit: () => null,
};
