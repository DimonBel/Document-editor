import { useCallback, useRef } from 'react';

/**
 * Puts the cursor in a dialog's first field once the dialog has finished
 * opening. Wrap the dialog's content in `ref={content}` and pass `afterOpenChange`.
 */
export function useDialogFocus() {
  const content = useRef<HTMLDivElement>(null);
  const afterOpenChange = useCallback((open: boolean) => {
    if (open) content.current?.querySelector<HTMLInputElement>('input')?.focus();
  }, []);
  return { content, afterOpenChange };
}
