import { Typography } from 'antd';
import {
  FileTextOutlined,
  FormOutlined,
  CodeOutlined,
  RightOutlined,
} from '@ant-design/icons';
import { useNavigate } from 'react-router';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { DocLibrary } from '../features/doc/DocLibrary';
import '../styles/workspace.css';

const { Text } = Typography;

const TOOLS = [
  {
    path: '/documents',
    label: 'Documents',
    description: 'Write and edit text together',
    icon: <FileTextOutlined />,
  },
  {
    path: '/whiteboard',
    label: 'Whiteboard',
    description: 'Draw and sketch in real time',
    icon: <FormOutlined />,
  },
  {
    path: '/latex',
    label: 'LaTeX Editor',
    description: 'Write, compile, and preview LaTeX',
    icon: <CodeOutlined />,
  },
];

export function WorkspacePage() {
  const navigate = useNavigate();
  useDocumentTitle('Workspace');

  return (
    <div className="workspace-page">
      <div className="workspace-page__inner">
        <header className="workspace-page__heading">
          <h1 className="page-title">Workspace</h1>
          <Text type="secondary">Pick a tool or open a recent document.</Text>
        </header>

        <section aria-labelledby="workspace-tools-heading">
          <h2 id="workspace-tools-heading" className="workspace-page__section-title">
            Tools
          </h2>
          <div className="workspace-tools">
            {TOOLS.map((tool) => (
              <button
                key={tool.path}
                type="button"
                className="workspace-tools__item"
                onClick={() => void navigate(tool.path)}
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
          <h2 id="workspace-documents-heading" className="workspace-page__section-title">
            Documents
          </h2>
          <DocLibrary onSelect={(doc) => void navigate(`/doc/${doc.id}`)} />
        </section>
      </div>
    </div>
  );
}
