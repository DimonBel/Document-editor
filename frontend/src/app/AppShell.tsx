import { useState, type ReactNode } from 'react';
import {
  Button,
  Drawer,
  Layout,
  Menu,
  message,
  type MenuProps,
} from 'antd';
import {
  HomeOutlined,
  FileTextOutlined,
  FormOutlined,
  CodeOutlined,
  MenuOutlined,
  LogoutOutlined,
} from '@ant-design/icons';
import { useAccount } from '../features/account/accountContext';
import '../styles/app-shell.css';

export type AppSection = 'workspace' | 'documents' | 'whiteboard' | 'latex';

const { Sider, Content } = Layout;

const NAV_ITEMS = [
  { key: 'workspace', icon: <HomeOutlined />, label: 'Workspace' },
  { key: 'documents', icon: <FileTextOutlined />, label: 'Documents' },
  { key: 'whiteboard', icon: <FormOutlined />, label: 'Whiteboard' },
  { key: 'latex', icon: <CodeOutlined />, label: 'LaTeX' },
];

const SECTION_LABELS: Record<AppSection, string> = {
  workspace: 'Workspace',
  documents: 'Documents',
  whiteboard: 'Whiteboard',
  latex: 'LaTeX Editor',
};

interface AppShellProps {
  active: AppSection;
  onNavigate: (section: AppSection) => void;
  onSignOut: () => Promise<void>;
  children: ReactNode;
}

export function AppShell({ active, onNavigate, onSignOut, children }: AppShellProps) {
  const account = useAccount();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [signingOut, setSigningOut] = useState(false);

  const navigate = (section: AppSection) => {
    setDrawerOpen(false);
    onNavigate(section);
  };

  const signOut = async () => {
    setSigningOut(true);
    try {
      await onSignOut();
    } catch (error) {
      message.error(error instanceof Error ? error.message : 'Could not sign out.');
      setSigningOut(false);
    }
  };

  const menuItems: MenuProps['items'] = NAV_ITEMS;

  const navPanel = (
    <div className="app-nav">
      <div className="app-nav__brand">Collaboration Hub</div>
      <Menu
        className="app-nav__menu"
        mode="inline"
        items={menuItems}
        selectedKeys={[active]}
        onClick={({ key }) => navigate(key as AppSection)}
      />
      <div className="app-nav__account">
        <div className="app-nav__email" title={account.email}>
          {account.email}
        </div>
        <Button
          type="text"
          size="small"
          icon={<LogoutOutlined />}
          loading={signingOut}
          onClick={signOut}
        >
          Sign out
        </Button>
      </div>
    </div>
  );

  return (
    <Layout className="app-shell" hasSider={active !== 'latex'}>
      {active !== 'latex' && <Sider width={232} className="app-shell__sider" theme="light" trigger={null}>
        {navPanel}
      </Sider>}
      <Layout className="app-shell__main">
        <header className="app-mobilebar">
          <Button
            type="text"
            icon={<MenuOutlined />}
            aria-label="Open navigation"
            onClick={() => setDrawerOpen(true)}
          />
          <span className="app-mobilebar__brand">Collaboration Hub</span>
          <span className="app-mobilebar__active">{SECTION_LABELS[active]}</span>
        </header>
        <Content className="app-shell__content">{children}</Content>
      </Layout>
      <Drawer
        className="app-drawer"
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        placement="left"
        width={264}
        title="Navigation"
      >
        {navPanel}
      </Drawer>
    </Layout>
  );
}
