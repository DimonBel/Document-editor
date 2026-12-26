import * as Y from 'yjs';

/**
 * Gives every new, still empty paragraph or heading its shared text at once.
 *
 * The editor binding creates that text only with the first character. Two people
 * starting to type in the same empty line would each create one, and merging the
 * two afterwards duplicates and reorders what they typed.
 */
export function keepTextInEmptyBlocks(doc: Y.Doc, isTextBlock: (name: string) => boolean): () => void {
  const fill = (type: unknown) => {
    if (!(type instanceof Y.XmlElement)) return;
    if (!isTextBlock(type.nodeName)) type.toArray().forEach(fill);
    else if (type.length === 0) type.insert(0, [new Y.XmlText()]);
  };

  // Still inside the transaction, so the text travels with its paragraph.
  const onChange = (transaction: Y.Transaction) => {
    if (!transaction.local) return;
    for (const parent of transaction.changed.keys()) {
      if (!(parent instanceof Y.XmlFragment)) continue;
      for (const child of parent.toArray()) {
        // Only what this change added: older content is left as it is.
        const item = child._item;
        if (item && item.id.clock >= (transaction.beforeState.get(item.id.client) ?? 0)) fill(child);
      }
    }
  };

  doc.on('beforeObserverCalls', onChange);
  return () => doc.off('beforeObserverCalls', onChange);
}
