import { Typography } from 'antd';
import {
  FileTextOutlined,
  FormOutlined,
  CodeOutlined,
  RightOutlined,
} from '@ant-design/icons';
import { DocLibrary } from '../features/doc/DocLibrary';
import '../styles/workspace.css';

const { Title, Text } = Typography;

interface WorkspacePageProps {
  onOpenDocument: (docId: string) => void;
  onDocuments: () => void;
  onWhiteboard: () => void;
  onLatex: () => void;
}

const TOOLS = [
  {
    key: 'documents',
    label: 'Documents',
    description: 'Write and edit text together',
    icon: <FileTextOutlined />,
  },
  {
    key: 'whiteboard',
    label: 'Whiteboard',
    description: 'Draw and sketch in real time',
    icon: <FormOutlined />,
  },
  {
    key: 'latex',
    label: 'LaTeX Editor',
    description: 'Write, compile, and preview LaTeX',
    icon: <CodeOutlined />,
  },
];

export function WorkspacePage({
  onOpenDocument,
  onDocuments,
  onWhiteboard,
  onLatex,
}: WorkspacePageProps) {
  const actions: Record<string, () => void> = {
    documents: onDocuments,
    whiteboard: onWhiteboard,
    latex: onLatex,
  };

  return (
    <div className="workspace-page">
      <div className="workspace-page__inner">
        <header className="workspace-page__heading">
          <Title level={2} className="workspace-page__title">Workspace</Title>
          <Text type="secondary">Pick a tool or open a recent document.</Text>
        </header>

        <section aria-labelledby="workspace-tools-heading">
          <Title level={4} id="workspace-tools-heading" className="workspace-page__section-title">
            Tools
          </Title>
          <div className="workspace-tools">
            {TOOLS.map((tool) => (
              <button
                key={tool.key}
                type="button"
                className="workspace-tools__item"
                onClick={actions[tool.key]}
              >
                <span className="workspace-tools__icon" aria-hidden>{tool.icon}</span>
                <span className="workspace-tools__text">
                  <span className="workspace-tools__label">{tool.label}</span>
                  <span className="workspace-tools__description">{tool.description}</span>
                </span>
                <RightOutlined className="workspace-tools__chevron" aria-hidden />
              </button>
            ))}
          </div>
        </section>

        <section aria-labelledby="workspace-documents-heading">
          <Title level={4} id="workspace-documents-heading" className="workspace-page__section-title">
            Documents
          </Title>
          <DocLibrary onSelect={(doc) => onOpenDocument(doc.id)} />
        </section>
      </div>
    </div>
  );
}
