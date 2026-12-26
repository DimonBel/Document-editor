import { useEffect, useRef } from 'react';
import { defaultKeymap, indentWithTab } from '@codemirror/commands';
import { bracketMatching, defaultHighlightStyle, indentOnInput, syntaxHighlighting } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { drawSelection, EditorView, highlightActiveLine, keymap, lineNumbers } from '@codemirror/view';
import { yCollab, yUndoManagerKeymap } from 'y-codemirror.next';
import type { Awareness } from 'y-protocols/awareness';
import * as Y from 'yjs';
import { cmExtensions } from './editorExtensions';

type Props = {
  text: Y.Text;
  /** Present in a room: shows where the others are typing. */
  awareness?: Awareness;
  onCreateEditor: (view: EditorView) => void;
};

/** A CodeMirror editor bound to a shared text. */
export function LatexSource({ text, awareness, onCreateEditor }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const created = useRef(onCreateEditor);
  created.current = onCreateEditor;

  useEffect(() => {
    if (!host.current) return;
    const undoManager = new Y.UndoManager(text);
    const view = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: text.toString(),
        extensions: [
          lineNumbers(),
          highlightActiveLine(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          syntaxHighlighting(defaultHighlightStyle),
          keymap.of([
            // Ctrl+Enter compiles; it must not also add a line.
            { key: 'Mod-Enter', run: () => true },
            ...yUndoManagerKeymap,
            ...defaultKeymap,
            indentWithTab,
          ]),
          ...cmExtensions,
          yCollab(text, awareness ?? null, { undoManager }),
          EditorView.contentAttributes.of({ 'aria-label': 'LaTeX source' }),
        ],
      }),
    });
    created.current(view);
    return () => {
      view.destroy();
      undoManager.destroy();
    };
  }, [text, awareness]);

  return <div ref={host} className="ltx-source-host" />;
}
