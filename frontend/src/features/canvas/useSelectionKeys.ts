import { useEffect } from 'react';

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** Delete removes the selected shape, the arrows move it, Escape lets it go. */
export function useSelectionKeys(selectedId: string | null, actions: {
  move: (id: string, dx: number, dy: number) => void;
  remove: (id: string) => void;
  clear: () => void;
}): void {
  const { move, remove, clear } = actions;

  useEffect(() => {
    if (!selectedId) return;
    const handler = (event: KeyboardEvent) => {
      // Fields and dialogs keep their own meaning of these keys.
      const target = event.target as Element | null;
      if (target?.closest?.('input, textarea, [contenteditable], .ant-drawer, .ant-modal, .ant-dropdown, .ant-slider')) return;
      const arrow = ARROWS[event.key];
      if (arrow) {
        const step = event.shiftKey ? 50 : 10;
        move(selectedId, arrow[0] * step, arrow[1] * step);
      } else if (event.key === 'Delete' || event.key === 'Backspace') {
        remove(selectedId);
        clear();
      } else if (event.key === 'Escape') {
        clear();
      } else {
        return;
      }
      event.preventDefault();
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [selectedId, move, remove, clear]);
}
