import type { DrawElement, Point } from '../../types';

/** A stored shape together with how far it has been moved since it was drawn. */
export type BoardShape = DrawElement & { offset: Point };

export interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

const NAMES: Record<string, string> = {
  Freehand: 'Freehand line',
  Eraser: 'Eraser stroke',
  Rectangle: 'Rectangle',
  Ellipse: 'Ellipse',
  Text: 'Text',
};

export function boundsOf(shape: BoardShape): Bounds {
  const { x: dx, y: dy } = shape.offset;
  const number = (key: string) => Number(shape[key] ?? 0);
  switch (shape.type) {
    case 'Freehand':
    case 'Eraser': {
      const points = (shape.points as number[] | undefined) ?? [];
      const xs = points.filter((_, index) => index % 2 === 0);
      const ys = points.filter((_, index) => index % 2 === 1);
      const left = Math.min(...xs);
      const top = Math.min(...ys);
      return { x: left + dx, y: top + dy, width: Math.max(...xs) - left, height: Math.max(...ys) - top };
    }
    case 'Rectangle':
      return { x: number('x') + dx, y: number('y') + dy, width: number('w'), height: number('h') };
    case 'Ellipse':
      return {
        x: number('x') - number('rx') + dx,
        y: number('y') - number('ry') + dy,
        width: number('rx') * 2,
        height: number('ry') * 2,
      };
    case 'Text': {
      const size = number('fontSize') || 18;
      // Close enough for a selection outline without measuring the glyphs.
      const width = String(shape.content ?? '').length * size * 0.55;
      return { x: number('x') + dx, y: number('y') + dy, width, height: size * 1.2 };
    }
    default:
      return { x: dx, y: dy, width: 0, height: 0 };
  }
}

export function boundsOfAll(shapes: BoardShape[]): Bounds | null {
  if (shapes.length === 0) return null;
  const all = shapes.map(boundsOf);
  const x = Math.min(...all.map((box) => box.x));
  const y = Math.min(...all.map((box) => box.y));
  return {
    x,
    y,
    width: Math.max(...all.map((box) => box.x + box.width)) - x,
    height: Math.max(...all.map((box) => box.y + box.height)) - y,
  };
}

/** How a shape is named in the list of objects and read aloud. */
export function describeShape(shape: BoardShape): string {
  const { x, y } = boundsOf(shape);
  const name = NAMES[shape.type] ?? shape.type;
  const content = shape.type === 'Text' ? ` “${String(shape.content ?? '')}”` : '';
  return `${name}${content} at ${Math.round(x)}, ${Math.round(y)}`;
}
