import { useEffect, useState } from 'react';
import type * as Y from 'yjs';

/** The content of a shared text, kept up to date. */
export function useSharedText(text: Y.Text | undefined): string {
  const [value, setValue] = useState(() => text?.toString() ?? '');

  useEffect(() => {
    if (!text) {
      setValue('');
      return;
    }
    const update = () => setValue(text.toString());
    update();
    text.observe(update);
    return () => text.unobserve(update);
  }, [text]);

  return value;
}

/** The items of a shared array, kept up to date. */
export function useSharedArray<T>(array: Y.Array<T> | undefined): T[] {
  const [items, setItems] = useState<T[]>([]);

  useEffect(() => {
    if (!array) {
      setItems([]);
      return;
    }
    const update = () => setItems(array.toArray());
    update();
    array.observe(update);
    return () => array.unobserve(update);
  }, [array]);

  return items;
}

export function replaceText(text: Y.Text, content: string): void {
  text.doc?.transact(() => {
    text.delete(0, text.length);
    text.insert(0, content);
  });
}
