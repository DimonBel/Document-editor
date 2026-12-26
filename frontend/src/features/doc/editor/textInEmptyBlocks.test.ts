import { describe, expect, it } from 'vitest';
import * as Y from 'yjs';
import { keepTextInEmptyBlocks } from './textInEmptyBlocks';

const isTextBlock = (name: string) => name === 'paragraph';

function watched() {
  const doc = new Y.Doc();
  const content = doc.getXmlFragment('content');
  keepTextInEmptyBlocks(doc, isTextBlock);
  return { doc, content };
}

const paragraph = () => new Y.XmlElement('paragraph');

/** Applies to `to` everything `from` has and `to` lacks. */
const send = (from: Y.Doc, to: Y.Doc) =>
  Y.applyUpdate(to, Y.encodeStateAsUpdate(from, Y.encodeStateVector(to)));

describe('keepTextInEmptyBlocks', () => {
  it('gives a new paragraph its text, also inside a new list', () => {
    const { content } = watched();
    const item = new Y.XmlElement('listItem');
    item.insert(0, [paragraph()]);

    content.insert(0, [paragraph(), item]);

    const first = content.get(0) as Y.XmlElement;
    const nested = (content.get(1) as Y.XmlElement).get(0) as Y.XmlElement;
    expect(first.get(0)).toBeInstanceOf(Y.XmlText);
    expect(nested.get(0)).toBeInstanceOf(Y.XmlText);
  });

  it('lets two people type into the same new paragraph without a second text', () => {
    const ada = watched();
    const ben = watched();
    ada.content.insert(0, [paragraph()]);
    send(ada.doc, ben.doc);
    const textOf = (side: typeof ada) => (side.content.get(0) as Y.XmlElement).get(0) as Y.XmlText;

    textOf(ada).insert(0, 'ada');
    textOf(ben).insert(0, 'ben');
    send(ada.doc, ben.doc);
    send(ben.doc, ada.doc);

    expect((ada.content.get(0) as Y.XmlElement).length).toBe(1);
    expect(textOf(ada).toString()).toBe(textOf(ben).toString());
    expect(textOf(ada).toString()).toHaveLength(6);
  });

  it('adds nothing to what arrives from others', () => {
    const other = new Y.Doc();
    other.getXmlFragment('content').insert(0, [paragraph()]);
    const { doc, content } = watched();

    send(other, doc);

    expect((content.get(0) as Y.XmlElement).length).toBe(0);
  });
});
