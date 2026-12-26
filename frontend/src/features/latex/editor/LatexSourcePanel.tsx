import { Button, Spin, Tooltip } from 'antd';
import { FontSizeOutlined } from '@ant-design/icons';
import type { EditorView } from '@codemirror/view';
import type { Awareness } from 'y-protocols/awareness';
import type * as Y from 'yjs';
import { SymbolPalette } from '../SymbolPalette';
import { LatexSource } from './LatexSource';

type Props = {
  /** Missing until the room's content has arrived. */
  text: Y.Text | undefined;
  awareness?: Awareness;
  editorBasis: string;
  onInsert: (command: string) => void;
  onCreateEditor: (view: EditorView) => void;
};

export function LatexSourcePanel({ text, awareness, editorBasis, onInsert, onCreateEditor }: Props) {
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
            {text
              ? <LatexSource text={text} awareness={awareness} onCreateEditor={onCreateEditor} />
              : <Spin className="ltx-source-loading" aria-label="Loading room" />}
          </div>
        </div>

  );
}
