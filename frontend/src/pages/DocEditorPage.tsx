import { useState } from 'react';
import { Breadcrumb, Button, Drawer, Tooltip } from 'antd';
import {
  MenuOutlined,
  ShareAltOutlined,
} from '@ant-design/icons';
import { useDocStore } from '../store/docStore';
import { DocLibrary } from '../features/doc/DocLibrary';
import { DocumentEditor, DocumentLoading } from '../features/doc/editor/DocumentEditor';
import { useAccount } from '../features/account/accountContext';
import { useCollabSession } from '../core/collab/useCollabSession';
import { usePeers } from '../core/collab/presence';
import { PeerAvatars } from '../shared/components/PeerAvatars';
import { StatusBadge } from '../shared/components/StatusBadge';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { DocInfo } from '../types';
import '../styles/documents.css';

export function DocEditorPage({ onBack }: { onBack?: () => void }) {
  const { docId, docTitle, leaveDoc } = useDocStore();
  const { email } = useAccount();
  const { session, connected, synced } = useCollabSession('doc', docId, email, leaveDoc);
  const peers = usePeers(session?.provider.awareness);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);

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
              <PeerAvatars peers={peers} />
              <Tooltip title="Invite people">
                <Button icon={<ShareAltOutlined />} onClick={() => setShareOpen(true)} disabled={!docId}>
                  Share
                </Button>
              </Tooltip>
            </div>
          </header>

          {session
            ? <DocumentEditor key={session.id} session={session} synced={synced} email={email} />
            : <DocumentLoading />}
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