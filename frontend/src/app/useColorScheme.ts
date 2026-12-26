import { useEffect, useState } from 'react';
import type { ColorScheme } from './palette';

const query = '(prefers-color-scheme: dark)';

export function systemColorScheme(): ColorScheme {
  return window.matchMedia(query).matches ? 'dark' : 'light';
}

/** The colour scheme of the operating system, followed as it changes. */
export function useColorScheme(): ColorScheme {
  const [scheme, setScheme] = useState(systemColorScheme);

  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => setScheme(systemColorScheme());
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, []);

  return scheme;
}
