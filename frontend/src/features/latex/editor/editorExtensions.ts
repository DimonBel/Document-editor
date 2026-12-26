import { HighlightStyle, StreamLanguage, syntaxHighlighting } from '@codemirror/language';
import { stex } from '@codemirror/legacy-modes/mode/stex';
import { EditorView } from '@codemirror/view';
import { tags } from '@lezer/highlight';

/** The colours are CSS variables, so one style serves both themes. */
const highlight = HighlightStyle.define([
  { tag: [tags.tagName, tags.keyword], color: 'var(--color-code-command)' },
  { tag: [tags.atom, tags.string, tags.special(tags.variableName)], color: 'var(--color-code-atom)' },
  { tag: tags.comment, color: 'var(--color-code-comment)' },
  { tag: tags.bracket, color: 'var(--color-code-bracket)' },
  { tag: tags.number, color: 'var(--color-code-number)' },
  { tag: tags.invalid, color: 'var(--color-error)' },
]);

export const cmExtensions = [
  StreamLanguage.define(stex),
  syntaxHighlighting(highlight),
  EditorView.theme({
    '&': { height: '100%', fontSize: '14px', backgroundColor: 'var(--color-surface)' },
    '.cm-scroller': { overflow: 'auto', fontFamily: 'var(--font-mono)' },
    '.cm-line': { padding: '0 12px' },
    '.cm-content, .cm-gutters': { color: 'var(--color-neutral-900)' },
    '.cm-content': { padding: '8px 0', caretColor: 'var(--color-neutral-900)' },
    '.cm-gutters': {
      backgroundColor: 'var(--color-neutral-100)',
      color: 'var(--color-neutral-500)',
      borderRightColor: 'var(--color-border)',
    },
    '.cm-cursor': { borderLeftColor: 'var(--color-neutral-900)' },
    '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'rgba(63, 122, 98, 0.10)' },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': {
      backgroundColor: 'rgba(63, 122, 98, 0.30)',
    },
  }),
  EditorView.lineWrapping,
];
