/**
 * Every colour of the application, in one place. The values become the CSS
 * variables the style sheets use and the tokens of the Ant Design theme.
 */
const light = {
  'brand-50': '#eef4f0',
  'brand-100': '#dce8e1',
  'brand-200': '#bed4c8',
  'brand-500': '#3d6b58',
  'brand-600': '#2f5d4a',
  'brand-700': '#244a3b',
  'success-500': '#336a4b',
  'success-50': '#eef6f0',
  'success-border': '#c9e0d1',
  'warning-500': '#8a5806',
  'warning-50': '#fdf7ec',
  'warning-border': '#ead4a8',
  error: '#b42318',
  'error-bg': '#fdf2f0',
  'error-border': '#f0d3cd',
  'neutral-0': '#ffffff',
  'neutral-50': '#fbfaf7',
  'neutral-100': '#f5f2ec',
  'neutral-200': '#ebe6dd',
  'neutral-300': '#ded8ce',
  // For decoration only: too pale for text.
  'neutral-400': '#a8a096',
  'neutral-500': '#6e6860',
  'neutral-600': '#635d56',
  'neutral-700': '#48433d',
  'neutral-800': '#2b2926',
  'neutral-900': '#1c1917',
  bg: '#fbfaf7',
  surface: '#fffdfa',
  sidebar: '#f5f2ec',
  border: '#e3ddd3',
  paper: '#ffffff',
  'menu-selected': '#e9e4da',
  'menu-hover': '#efebe3',
  // The board stays light in both themes, so that everyone sees the same colours.
  canvas: '#faf8f4',
  'canvas-dots': '#ded8cd',
  'code-command': '#0b6b52',
  'code-atom': '#3b2a9e',
  'code-comment': '#8a4b08',
  'code-bracket': '#4b4640',
  'code-number': '#155a86',
};

type Palette = typeof light;

const dark: Palette = {
  ...light,
  'brand-50': '#1d2a23',
  'brand-100': '#24352c',
  'brand-200': '#2f4a3c',
  'brand-500': '#7fb59a',
  'brand-600': '#8cc3a8',
  'brand-700': '#a6d4bd',
  'success-500': '#7cc197',
  'success-50': '#1b2a21',
  'success-border': '#2f4a3a',
  'warning-500': '#e0b055',
  'warning-50': '#2c2414',
  'warning-border': '#5a4a25',
  error: '#f0887e',
  'error-bg': '#2e1b19',
  'error-border': '#5a2f2a',
  'neutral-0': '#1f1d1a',
  'neutral-50': '#1a1815',
  'neutral-100': '#24211d',
  'neutral-200': '#2e2a25',
  'neutral-300': '#3d3832',
  'neutral-400': '#6f685f',
  'neutral-500': '#a69f94',
  'neutral-600': '#b5aea3',
  'neutral-700': '#cdc7bd',
  'neutral-800': '#e2ddd4',
  'neutral-900': '#f2efe9',
  bg: '#171512',
  surface: '#1f1d1a',
  sidebar: '#1b1916',
  border: '#35302a',
  paper: '#201e1b',
  'menu-selected': '#332f29',
  'menu-hover': '#2a2722',
  'code-command': '#7fd0b2',
  'code-atom': '#b9a8ff',
  'code-comment': '#d9a066',
  'code-bracket': '#cdc7bd',
  'code-number': '#86c5ee',
};

export type ColorScheme = 'light' | 'dark';

export const palettes: Record<ColorScheme, Palette> = { light, dark };

/** Writes the palette to the CSS variables `--color-*`. */
export function applyPalette(scheme: ColorScheme): void {
  const root = document.documentElement;
  for (const [name, value] of Object.entries(palettes[scheme])) {
    root.style.setProperty(`--color-${name}`, value);
  }
  root.style.colorScheme = scheme;
}
