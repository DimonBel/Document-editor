import { Typography } from 'antd';
import { useDocStore } from '../../store/docStore';
import { DocLibrary } from './DocLibrary';
import '../../styles/document-selector.css';

const { Title, Text } = Typography;

export function DocSelector() {
  const { joinDoc } = useDocStore();

  return (
    <div className="doc-cabinet">
      <div className="doc-cabinet__inner">
        <header className="doc-cabinet__heading">
          <Title level={2} className="doc-cabinet__title">Documents</Title>
          <Text type="secondary">Search, create, or open a document to start writing.</Text>
        </header>
        <DocLibrary onSelect={(doc) => joinDoc(doc.id, doc.title)} />
      </div>
    </div>
  );
}
