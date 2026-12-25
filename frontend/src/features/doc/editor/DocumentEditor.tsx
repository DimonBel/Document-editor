import { useRef } from 'react';
import { Button, Tooltip } from 'antd';
import {
  BoldOutlined, ItalicOutlined, UnderlineOutlined,
  AlignLeftOutlined, AlignCenterOutlined, AlignRightOutlined,
} from '@ant-design/icons';
import { useDocumentSession } from './useDocumentSession';

export function DocumentEditor() {
  const editorRef = useRef<HTMLDivElement>(null);
  const { handleInput } = useDocumentSession(editorRef);
  const execCommand = (command: string, value?: string) => {
    document.execCommand(command, false, value);
    editorRef.current?.focus();
    handleInput();
  };

  const formatButtons = [
    { title: 'Bold (Ctrl+B)', label: 'Bold', icon: <BoldOutlined />, command: 'bold' },
    { title: 'Italic (Ctrl+I)', label: 'Italic', icon: <ItalicOutlined />, command: 'italic' },
    { title: 'Underline (Ctrl+U)', label: 'Underline', icon: <UnderlineOutlined />, command: 'underline' },
  ];
  const alignButtons = [
    { title: 'Align left', label: 'Align left', icon: <AlignLeftOutlined />, command: 'justifyLeft' },
    { title: 'Align center', label: 'Align center', icon: <AlignCenterOutlined />, command: 'justifyCenter' },
    { title: 'Align right', label: 'Align right', icon: <AlignRightOutlined />, command: 'justifyRight' },
  ];

  return (
    <>
    <div className="doc-toolbar" role="toolbar" aria-label="Text formatting">
      {formatButtons.map((action) => (
        <Tooltip key={action.command} title={action.title}>
          <Button
            type="text"
            size="small"
            className="doc-toolbar__btn"
            icon={action.icon}
            aria-label={action.label}
            onClick={() => execCommand(action.command)}
          />
        </Tooltip>
      ))}
      <div className="doc-toolbar__divider" aria-hidden />
      {alignButtons.map((action) => (
        <Tooltip key={action.command} title={action.title}>
          <Button
            type="text"
            size="small"
            className="doc-toolbar__btn"
            icon={action.icon}
            aria-label={action.label}
            onClick={() => execCommand(action.command)}
          />
        </Tooltip>
      ))}
    </div>

    <div className="doc-editor-container">
      <div className="doc-editor-paper">
        <div
          ref={editorRef}
          className="doc-editor-content"
          contentEditable
          suppressContentEditableWarning
          onInput={handleInput}
          data-placeholder="Start typing your document..."
        />
      </div>
    </div>
    </>
  );
}
