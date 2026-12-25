import { Button, Tooltip } from 'antd';
import { FontSizeOutlined } from '@ant-design/icons';
import CodeMirror from '@uiw/react-codemirror';
import type { EditorView } from '@codemirror/view';
import { SymbolPalette } from '../SymbolPalette';
import { cmExtensions } from './editorExtensions';

type Props = {
  source: string;
  editorBasis: string;
  onSourceChange: (source: string) => void;
  onInsert: (command: string) => void;
  onCreateEditor: (view: EditorView) => void;
};

export function LatexSourcePanel({ source, editorBasis, onSourceChange, onInsert, onCreateEditor }: Props) {
  return (
        <div className="ltx-panel ltx-panel--editor" style={{ flexBasis: editorBasis }}>
          <div className="ltx-panel__label">
            Source
            <span className="ltx-panel__hint">Ctrl+Enter to compile</span>
            <span className="ltx-panel__spacer" />
            <Tooltip title="Insert LaTeX symbol">
              <SymbolPalette onInsert={onInsert}>
                <Button size="small" icon={<FontSizeOutlined />}>Symbols</Button>
              </SymbolPalette>
            </Tooltip>
          </div>
          <div className="ltx-editor-body ltx-editor-body--cm">
            <CodeMirror
              value={source}
              extensions={cmExtensions}
              onChange={onSourceChange}
              onCreateEditor={onCreateEditor}
              theme="light"
              height="100%"
              basicSetup={{
                lineNumbers: true,
                foldGutter: false,
                dropCursor: false,
                allowMultipleSelections: false,
                indentOnInput: true,
                bracketMatching: true,
                autocompletion: false,
                highlightActiveLine: true,
                highlightSelectionMatches: false,
              }}
            />
          </div>
        </div>

  );
}
