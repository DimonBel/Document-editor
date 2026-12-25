import { useMemo } from 'react';
import { extractOutline } from '../utils/extractOutline';

export function useOutline(source: string) {
  return useMemo(() => extractOutline(source), [source]);
}
