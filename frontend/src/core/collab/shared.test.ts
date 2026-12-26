import { describe, expect, it } from 'vitest';
import * as Y from 'yjs';
import { presenceUser } from './presence';
import { replaceText } from './useShared';

describe('replaceText', () => {
  it('swaps the content in one change, so one update carries it', () => {
    const doc = new Y.Doc();
    const text = doc.getText('latex');
    text.insert(0, 'old');
    let updates = 0;
    doc.on('update', () => updates++);

    replaceText(text, 'new');

    expect(text.toString()).toBe('new');
    expect(updates).toBe(1);
  });
});

describe('presenceUser', () => {
  it('shows the name part of the address in a colour that stays the same', () => {
    const user = presenceUser('ada@example.test');

    expect(user.name).toBe('ada');
    expect(presenceUser('ada@example.test').color).toBe(user.color);
  });
});
