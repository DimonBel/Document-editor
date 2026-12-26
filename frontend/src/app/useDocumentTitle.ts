import { useEffect } from 'react';

const PRODUCT = 'Collaboration Hub';

/** Names the browser tab after the screen. */
export function useDocumentTitle(title: string | undefined): void {
  useEffect(() => {
    document.title = title ? `${title} · ${PRODUCT}` : PRODUCT;
  }, [title]);
}
