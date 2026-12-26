import { describe, expect, it } from 'vitest';
import { fit, HOME, zoomAt } from './viewport';

describe('zoomAt', () => {
  it('keeps the board point under the pointer where it is', () => {
    const view = { x: 40, y: 10, scale: 1 };
    const anchor = { x: 200, y: 100 };

    const zoomed = zoomAt(view, anchor, 2);

    const before = { x: (anchor.x - view.x) / view.scale, y: (anchor.y - view.y) / view.scale };
    const after = { x: (anchor.x - zoomed.x) / zoomed.scale, y: (anchor.y - zoomed.y) / zoomed.scale };
    expect(after).toEqual(before);
  });

  it('stays within the zoom limits', () => {
    expect(zoomAt(HOME, { x: 0, y: 0 }, 1000).scale).toBe(4);
    expect(zoomAt(HOME, { x: 0, y: 0 }, 0.0001).scale).toBe(0.1);
  });
});

describe('fit', () => {
  const size = { width: 800, height: 600 };

  it('returns to the start for an empty board', () => {
    expect(fit(null, size)).toEqual(HOME);
  });

  it('centres small content without enlarging it', () => {
    const view = fit({ x: 0, y: 0, width: 100, height: 100 }, size);

    expect(view).toEqual({ scale: 1, x: 350, y: 250 });
  });

  it('shrinks large content until it shows', () => {
    const view = fit({ x: 0, y: 0, width: 1408, height: 100 }, size);

    expect(view.scale).toBe(0.5);
  });
});
