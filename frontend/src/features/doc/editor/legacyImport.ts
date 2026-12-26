import { getSchema } from '@tiptap/core';
import { generateJSON } from '@tiptap/html';
import { prosemirrorJSONToYXmlFragment } from '@tiptap/y-tiptap';
import * as Y from 'yjs';
import { CONTENT_FIELD, contentExtensions } from './extensions';

/**
 * Brings HTML saved before collaboration into a shared document. Every page that
 * imports the same HTML produces the same update, so doing it twice at once
 * does not repeat the text.
 */
export function importLegacyHtml(target: Y.Doc, html: string): void {
  const source = new Y.Doc();
  source.clientID = 1;
  const content = generateJSON(html, contentExtensions);
  prosemirrorJSONToYXmlFragment(getSchema(contentExtensions), content,
    source.getXmlFragment(CONTENT_FIELD));
  Y.applyUpdate(target, Y.encodeStateAsUpdate(source));
  source.destroy();
}
