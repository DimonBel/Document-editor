import { useState } from 'react';
import { Breadcrumb, Button, Drawer, Tooltip } from 'antd';
import {
  MenuOutlined,
  ShareAltOutlined,
} from '@ant-design/icons';
import { useDocStore } from '../store/docStore';
import { DocLibrary } from '../features/doc/DocLibrary';
import { DocumentEditor } from '../features/doc/editor/DocumentEditor';
import { StatusBadge } from '../shared/components/StatusBadge';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { DocInfo } from '../types';
import '../styles/documents.css';

const COLORS = ['#FF6B6B', '#4ECDC4', '#45B7D1', '#96CEB4', '#FFEAA7', '#DDA0DD', '#98D8C8', '#F7DC6F'];

function getCursorColor(clientId: string): string {
  let hash = 0;
  for (let i = 0; i < clientId.length; i++) {
    hash = clientId.charCodeAt(i) + ((hash << 5) - hash);
  }
  return COLORS[Math.abs(hash) % COLORS.length];
}

export function DocEditorPage({ onBack }: { onBack?: () => void }) {
  const { docId, docTitle, connected, clientId } = useDocStore();
  const [pickerOpen, setPickerOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const clientName = useDocStore.getState().clientName;

  const selectDoc = (doc: DocInfo) => {
    setPickerOpen(false);
    useDocStore.getState().joinDoc(doc.id, doc.title);
    window.history.replaceState({}, '', `/doc/${doc.id}`);
  };


  return (
    <div className="doc-page">
      <div className="doc-layout">
        <aside className="doc-picker" aria-label="Document library">
          <div className="doc-picker__heading">Documents</div>
          <DocLibrary activeId={docId} onSelect={selectDoc} />
        </aside>

        <section className="doc-workspace">
          <header className="doc-header">
            <div className="doc-header__left">
              <Button
                className="doc-library-toggle"
                type="text"
                icon={<MenuOutlined />}
                aria-label="Open document list"
                onClick={() => setPickerOpen(true)}
              />
              <Breadcrumb
                className="doc-breadcrumb"
                items={[
                  {
                    title: onBack ? (
                      <button type="button" className="doc-crumb-link" onClick={onBack}>Documents</button>
                    ) : 'Documents',
                  },
                  { title: docTitle || 'Untitled' },
                ]}
              />
            </div>

            <div className="doc-header__right">
              <StatusBadge status={connected ? 'connected' : 'reconnecting'} />
              <div className="doc-header__collaborators">
                <Tooltip title={`${clientName} (you)`}>
                  <span
                    className="doc-header__avatar"
                    style={{ backgroundColor: getCursorColor(clientId) }}
                  >
                    {clientName.charAt(0).toUpperCase()}
                  </span>
                </Tooltip>
              </div>
              <Tooltip title="Invite people">
                <Button icon={<ShareAltOutlined />} onClick={() => setShareOpen(true)} disabled={!docId}>
                  Share
                </Button>
              </Tooltip>
            </div>
          </header>

          <DocumentEditor />
        </section>
      </div>

      {docId && (
        <ShareDialog kind="document" id={docId} open={shareOpen} onClose={() => setShareOpen(false)} />
      )}

      <Drawer
        className="doc-picker-drawer"
        title="Documents"
        placement="left"
        width={300}
        open={pickerOpen}
        onClose={() => setPickerOpen(false)}
      >
        <DocLibrary activeId={docId} onSelect={selectDoc} />
      </Drawer>
    </div>
  );
}