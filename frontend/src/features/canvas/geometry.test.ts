import { describe, expect, it } from 'vitest';
import { boundsOf, boundsOfAll, describeShape, type BoardShape } from './geometry';

const shape = (fields: Record<string, unknown>, offset = { x: 0, y: 0 }) =>
  ({ id: '1', offset, ...fields }) as unknown as BoardShape;

describe('boundsOf', () => {
  it('moves a rectangle by how far it was dragged', () => {
    const moved = shape({ type: 'Rectangle', x: 10, y: 20, w: 30, h: 40 }, { x: 5, y: -5 });

    expect(boundsOf(moved)).toEqual({ x: 15, y: 15, width: 30, height: 40 });
  });

  it('centres an ellipse on its point', () => {
    const ellipse = shape({ type: 'Ellipse', x: 50, y: 50, rx: 20, ry: 10 });

    expect(boundsOf(ellipse)).toEqual({ x: 30, y: 40, width: 40, height: 20 });
  });

  it('surrounds every point of a freehand line', () => {
    const line = shape({ type: 'Freehand', points: [5, 9, 1, 2, 7, 4] });

    expect(boundsOf(line)).toEqual({ x: 1, y: 2, width: 6, height: 7 });
  });
});

describe('boundsOfAll', () => {
  it('is nothing for an empty board', () => {
    expect(boundsOfAll([])).toBeNull();
  });

  it('surrounds every shape', () => {
    const shapes = [
      shape({ type: 'Rectangle', x: 0, y: 0, w: 10, h: 10 }),
      shape({ type: 'Rectangle', x: 90, y: 40, w: 10, h: 10 }),
    ];

    expect(boundsOfAll(shapes)).toEqual({ x: 0, y: 0, width: 100, height: 50 });
  });
});

describe('describeShape', () => {
  it('names a label by its text and place', () => {
    const label = shape({ type: 'Text', x: 10.4, y: 20.6, content: 'Hello' });

    expect(describeShape(label)).toBe('Text “Hello” at 10, 21');
  });
});
