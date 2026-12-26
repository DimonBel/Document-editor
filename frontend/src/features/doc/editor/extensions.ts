import { TextAlign } from '@tiptap/extension-text-align';
import { StarterKit } from '@tiptap/starter-kit';

/** The name of the shared fragment that holds a document. */
export const CONTENT_FIELD = 'content';

/** What a document may contain. Anything else in pasted or imported HTML is dropped. */
export const contentExtensions = [
  StarterKit.configure({
    // Collaboration brings its own undo, which only undoes your own changes.
    undoRedo: false,
    link: { openOnClick: false },
  }),
  TextAlign.configure({ types: ['heading', 'paragraph'] }),
];
