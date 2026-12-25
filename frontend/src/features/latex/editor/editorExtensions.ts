import { StreamLanguage } from '@codemirror/language';
import { stex } from '@codemirror/legacy-modes/mode/stex';
import { EditorView } from '@codemirror/view';

export const cmExtensions = [
  StreamLanguage.define(stex),
  EditorView.theme({
    '&': { height: '100%', fontSize: '14px' },
    '.cm-scroller': { overflow: 'auto', fontFamily: '"Fira Code", "Consolas", monospace' },
    '.cm-content': { padding: '8px 0' },
    '.cm-line': { padding: '0 12px' },
  }),
  EditorView.lineWrapping,
];
