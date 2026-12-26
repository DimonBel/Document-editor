import { useCallback, useEffect, useState } from 'react';
import { Breadcrumb, Button, Drawer, message, Tooltip } from 'antd';
import { MenuOutlined, ShareAltOutlined } from '@ant-design/icons';
import { useNavigate, useParams } from 'react-router';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { ApiError } from '../core/api/docsApi';
import { usePeers } from '../core/collab/presence';
import { useCollabSession } from '../core/collab/useCollabSession';
import { useAccount } from '../features/account/accountContext';
import { DocLibrary } from '../features/doc/DocLibrary';
import { DocumentEditor, DocumentLoading } from '../features/doc/editor/DocumentEditor';
import { useDocument, useDocumentActions } from '../features/doc/queries';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { ItemMenu } from '../shared/components/ItemMenu';
import { PeerAvatars } from '../shared/components/PeerAvatars';
import { StatusBadge } from '../shared/components/StatusBadge';
import type { DocInfo } from '../types';
import '../styles/documents.css';

export function DocEditorPage() {
  const { docId = '' } = useParams();
  const navigate = useNavigate();
  const { email } = useAccount();
  const { data: doc, error } = useDocument(docId);
  const { rename, remove } = useDocumentActions();
  const leave = useCallback(() => void navigate('/documents', { replace: true }), [navigate]);
  const collab = useCollabSession('doc', docId, email, leave);
  const { session, synced } = collab;
  const peers = usePeers(session?.provider.awareness);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const title = doc?.title ?? 'Document';
  useDocumentTitle(title);

  // Deleted, or not shared with this account.
  useEffect(() => {
    if (error instanceof ApiError && error.status === 404) {
      message.error('Document not found');
      leave();
    }
  }, [error, leave]);

  const selectDoc = (next: DocInfo) => {
    setPickerOpen(false);
    void navigate(`/doc/${next.id}`);
  };

  return (
    <div className="doc-page">
      <h1 className="sr-only">{title}</h1>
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
                    title: (
                      <button type="button" className="doc-crumb-link" onClick={() => void navigate('/documents')}>
                        Documents
                      </button>
                    ),
                  },
                  { title },
                ]}
              />
              {doc && (
                <ItemMenu
                  kind="document"
                  name={doc.title}
                  onRename={(next) => rename({ id: doc.id, title: next })}
                  onDelete={doc.role === 'owner' ? async () => {
                    await remove(doc.id);
                    leave();
                  } : undefined}
                />
              )}
            </div>

            <div className="doc-header__right">
              <StatusBadge state={collab} />
              <PeerAvatars peers={peers} />
              <Tooltip title="Invite people">
                <Button icon={<ShareAltOutlined />} onClick={() => setShareOpen(true)}>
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

      <ShareDialog kind="document" id={docId} open={shareOpen} onClose={() => setShareOpen(false)} />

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
