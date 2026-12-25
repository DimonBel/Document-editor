import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type KeyboardEvent as ReactKeyboardEvent } from 'react';

export function usePaneLayout() {
  const workspaceRef = useRef<HTMLDivElement>(null);
  const resizingRef = useRef(false);
  const [editorRatio, setEditorRatio] = useState(0.56);
  const [mobileView, setMobileView] = useState<'source' | 'preview'>('source');
  const endResize = useCallback(() => {
    if (!resizingRef.current) return;
    resizingRef.current = false;
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
  }, []);

  useEffect(() => {
    const onPointerMove = (event: PointerEvent) => {
      if (!resizingRef.current) return;
      const workspace = workspaceRef.current;
      if (!workspace) return;
      const rect = workspace.getBoundingClientRect();
      const narrow = window.matchMedia('(max-width: 900px)').matches;
      const outlineWidth = narrow ? 0 : 196;
      const dividerWidth = narrow ? 0 : 6;
      const usable = rect.width - outlineWidth - dividerWidth;
      if (usable <= 0) return;
      const ratio = (event.clientX - rect.left - outlineWidth) / usable;
      setEditorRatio(Math.min(0.75, Math.max(0.25, ratio)));
    };
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', endResize);
    window.addEventListener('pointercancel', endResize);
    return () => {
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', endResize);
      window.removeEventListener('pointercancel', endResize);
      endResize();
    };
  }, [endResize]);

  const startResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    event.preventDefault();
    resizingRef.current = true;
    event.currentTarget.setPointerCapture?.(event.pointerId);
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
  };

  const onDividerKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault();
      const delta = event.key === 'ArrowLeft' ? -0.03 : 0.03;
      setEditorRatio((ratio) => Math.min(0.75, Math.max(0.25, ratio + delta)));
    }
  };

  return { workspaceRef, editorRatio, mobileView, setMobileView, startResize, endResize, onDividerKeyDown };
}
