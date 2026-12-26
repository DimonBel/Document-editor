import { Typography } from 'antd';
import { useNavigate } from 'react-router';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { DocLibrary } from '../features/doc/DocLibrary';
import '../styles/document-selector.css';

const { Text } = Typography;

export function DocumentsPage() {
  const navigate = useNavigate();
  useDocumentTitle('Documents');

  return (
    <div className="doc-cabinet">
      <div className="doc-cabinet__inner">
        <header className="doc-cabinet__heading">
          <h1 className="page-title">Documents</h1>
          <Text type="secondary">Search, create, or open a document to start writing.</Text>
        </header>
        <DocLibrary onSelect={(doc) => void navigate(`/doc/${doc.id}`)} />
      </div>
    </div>
  );
}
