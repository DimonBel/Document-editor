import { Button, Tooltip } from 'antd';
import {
  AlignCenterOutlined, AlignLeftOutlined, AlignRightOutlined, BoldOutlined, ItalicOutlined,
  OrderedListOutlined, RedoOutlined, UnderlineOutlined, UndoOutlined, UnorderedListOutlined,
} from '@ant-design/icons';
import { useEditorState, type Editor } from '@tiptap/react';
import type { ReactNode } from 'react';

interface Action {
  label: string;
  hint?: string;
  icon: ReactNode;
  run: (editor: Editor) => void;
  active?: (editor: Editor) => boolean;
}

const chain = (editor: Editor) => editor.chain().focus();

const GROUPS: Action[][] = [
  [
    { label: 'Undo', hint: 'Ctrl+Z', icon: <UndoOutlined />, run: (e) => chain(e).undo().run() },
    { label: 'Redo', hint: 'Ctrl+Y', icon: <RedoOutlined />, run: (e) => chain(e).redo().run() },
  ],
  [
    { label: 'Heading 1', icon: 'H1', run: (e) => chain(e).toggleHeading({ level: 1 }).run(),
      active: (e) => e.isActive('heading', { level: 1 }) },
    { label: 'Heading 2', icon: 'H2', run: (e) => chain(e).toggleHeading({ level: 2 }).run(),
      active: (e) => e.isActive('heading', { level: 2 }) },
  ],
  [
    { label: 'Bold', hint: 'Ctrl+B', icon: <BoldOutlined />, run: (e) => chain(e).toggleBold().run(),
      active: (e) => e.isActive('bold') },
    { label: 'Italic', hint: 'Ctrl+I', icon: <ItalicOutlined />, run: (e) => chain(e).toggleItalic().run(),
      active: (e) => e.isActive('italic') },
    { label: 'Underline', hint: 'Ctrl+U', icon: <UnderlineOutlined />,
      run: (e) => chain(e).toggleUnderline().run(), active: (e) => e.isActive('underline') },
  ],
  [
    { label: 'Bulleted list', icon: <UnorderedListOutlined />, run: (e) => chain(e).toggleBulletList().run(),
      active: (e) => e.isActive('bulletList') },
    { label: 'Numbered list', icon: <OrderedListOutlined />, run: (e) => chain(e).toggleOrderedList().run(),
      active: (e) => e.isActive('orderedList') },
  ],
  [
    { label: 'Align left', icon: <AlignLeftOutlined />, run: (e) => chain(e).setTextAlign('left').run(),
      active: (e) => e.isActive({ textAlign: 'left' }) },
    { label: 'Align center', icon: <AlignCenterOutlined />, run: (e) => chain(e).setTextAlign('center').run(),
      active: (e) => e.isActive({ textAlign: 'center' }) },
    { label: 'Align right', icon: <AlignRightOutlined />, run: (e) => chain(e).setTextAlign('right').run(),
      active: (e) => e.isActive({ textAlign: 'right' }) },
  ],
];

export function DocumentToolbar({ editor }: { editor: Editor | null }) {
  const active = useEditorState({
    editor,
    selector: ({ editor: current }) =>
      GROUPS.flat().map((action) => (current && action.active ? action.active(current) : false)),
  });
  let index = 0;

  return (
    <div className="doc-toolbar" role="toolbar" aria-label="Text formatting">
      {GROUPS.map((group, position) => (
        <div className="doc-toolbar__group" key={group[0].label}>
          {position > 0 && <div className="doc-toolbar__divider" aria-hidden />}
          {group.map((action) => {
            const pressed = active?.[index++] ?? false;
            return (
              <Tooltip key={action.label} title={action.hint ? `${action.label} (${action.hint})` : action.label}>
                <Button
                  type="text"
                  size="small"
                  className={`doc-toolbar__btn${pressed ? ' doc-toolbar__btn--active' : ''}`}
                  aria-label={action.label}
                  aria-pressed={action.active ? pressed : undefined}
                  disabled={!editor}
                  onClick={() => editor && action.run(editor)}
                >
                  {action.icon}
                </Button>
              </Tooltip>
            );
          })}
        </div>
      ))}
    </div>
  );
}
