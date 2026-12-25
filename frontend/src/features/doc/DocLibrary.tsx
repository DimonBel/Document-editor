import { useState } from 'react';
import { Input, Button, Modal, Spin } from 'antd';
import {
  PlusOutlined,
  SearchOutlined,
  FileTextOutlined,
  TeamOutlined,
  RightOutlined,
} from '@ant-design/icons';
import { useDocList } from './useDocList';
import { CreateDocForm } from './CreateDocForm';
import { DocInfo } from '../../types';
import '../../styles/document-library.css';

interface DocLibraryProps {
  activeId?: string | null;
  onSelect: (doc: DocInfo) => void;
}

/**
 * Searchable document list with the shared creation flow. Used by the
 * Documents screen, the workspace dashboard, and the editor picker.
 */
export function DocLibrary({ activeId, onSelect }: DocLibraryProps) {
  const { docs, loading, error, createDoc, refresh } = useDocList();
  const [searchTerm, setSearchTerm] = useState('');
  const [showCreate, setShowCreate] = useState(false);

  const filteredDocs = docs.filter(doc =>
    doc.title.toLowerCase().includes(searchTerm.trim().toLowerCase()),
  );

  return (
    <div className="doc-library">
      <div className="doc-library__controls">
        <Input
          aria-label="Search documents"
          placeholder="Search documents"
          prefix={<SearchOutlined />}
          value={searchTerm}
          allowClear
          onChange={(e) => setSearchTerm(e.target.value)}
        />
        <Button
          type="primary"
          icon={<PlusOutlined />}
          onClick={() => setShowCreate(true)}
        >
          New document
        </Button>
      </div>

      {loading ? (
        <div className="doc-library__status" role="status">
          <Spin />
          <span>Loading documents…</span>
        </div>
      ) : error ? (
        <div className="doc-library__status doc-library__status--error" role="alert">
          <span>{error}</span>
          <Button size="small" onClick={refresh}>Retry</Button>
        </div>
      ) : filteredDocs.length === 0 ? (
        <div className="doc-library__empty">
          <FileTextOutlined aria-hidden />
          <span>
            {searchTerm ? 'No documents match your search.' : 'No documents yet.'}
          </span>
          {!searchTerm && (
            <Button onClick={() => setShowCreate(true)}>Create your first document</Button>
          )}
        </div>
      ) : (
        <ul className="doc-library__list">
          {filteredDocs.map(doc => (
            <li key={doc.id}>
              <button
                type="button"
                className={`doc-library__item${doc.id === activeId ? ' doc-library__item--active' : ''}`}
                aria-current={doc.id === activeId ? 'true' : undefined}
                onClick={() => onSelect(doc)}
              >
                <FileTextOutlined className="doc-library__icon" aria-hidden />
                <span className="doc-library__title">{doc.title}</span>
                {doc.client_count !== undefined && (
                  <span className="doc-library__meta" title={`${doc.client_count} online`}>
                    <TeamOutlined aria-hidden /> {doc.client_count}
                  </span>
                )}
                <RightOutlined className="doc-library__chevron" aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}

      <Modal
        title="Create new document"
        open={showCreate}
        onCancel={() => setShowCreate(false)}
        footer={null}
        width={400}
        destroyOnHidden
      >
        <CreateDocForm
          createDoc={createDoc}
          onCreated={(doc) => {
            setShowCreate(false);
            onSelect(doc);
          }}
          onCancel={() => setShowCreate(false)}
        />
      </Modal>
    </div>
  );
}
