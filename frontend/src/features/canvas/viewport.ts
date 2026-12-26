import type { Point } from '../../types';
import type { Bounds } from './geometry';

/** Where the board is scrolled to and how far it is zoomed. */
export interface Viewport {
  x: number;
  y: number;
  scale: number;
}

export interface Size {
  width: number;
  height: number;
}

export const HOME: Viewport = { x: 0, y: 0, scale: 1 };
const MIN_SCALE = 0.1;
const MAX_SCALE = 4;
const MARGIN = 48;

const clamp = (scale: number) => Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale));

/** Zooms so that the board under `anchor`, a point on screen, stays there. */
export function zoomAt(view: Viewport, anchor: Point, factor: number): Viewport {
  const scale = clamp(view.scale * factor);
  const ratio = scale / view.scale;
  return {
    scale,
    x: anchor.x - (anchor.x - view.x) * ratio,
    y: anchor.y - (anchor.y - view.y) * ratio,
  };
}

/** Shows all of `content`, without enlarging it. */
export function fit(content: Bounds | null, size: Size): Viewport {
  if (!content) return HOME;
  const scale = clamp(Math.min(
    1,
    (size.width - MARGIN * 2) / Math.max(content.width, 1),
    (size.height - MARGIN * 2) / Math.max(content.height, 1),
  ));
  return {
    scale,
    x: (size.width - content.width * scale) / 2 - content.x * scale,
    y: (size.height - content.height * scale) / 2 - content.y * scale,
  };
}
