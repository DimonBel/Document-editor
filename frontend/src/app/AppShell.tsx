import { Suspense, useState } from 'react';
import {
  Button,
  Drawer,
  Layout,
  Menu,
  message,
  Spin,
} from 'antd';
import {
  HomeOutlined,
  FileTextOutlined,
  FormOutlined,
  CodeOutlined,
  MenuOutlined,
  LogoutOutlined,
} from '@ant-design/icons';
import { Outlet, useLocation, useNavigate } from 'react-router';
import { useAccount, useSignOut } from '../features/account/accountContext';
import { ErrorBoundary } from '../shared/components/ErrorBoundary';
import '../styles/app-shell.css';

const { Sider, Content } = Layout;

const SECTIONS = [
  { key: '/', icon: <HomeOutlined />, label: 'Workspace', match: /^\/$/ },
  { key: '/documents', icon: <FileTextOutlined />, label: 'Documents', match: /^\/(documents|doc\/)/ },
  { key: '/whiteboard', icon: <FormOutlined />, label: 'Whiteboard', match: /^\/(whiteboard|room\/)/ },
  { key: '/latex', icon: <CodeOutlined />, label: 'LaTeX', match: /^\/latex/ },
];

export function AppShell() {
  const account = useAccount();
  const onSignOut = useSignOut();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [signingOut, setSigningOut] = useState(false);

  const active = SECTIONS.find((section) => section.match.test(pathname)) ?? SECTIONS[0];
  // The LaTeX editor needs the width, so its navigation is a narrow rail.
  const compact = active.key === '/latex';

  const signOut = async () => {
    setSigningOut(true);
    try {
      await onSignOut();
    } catch (error) {
      message.error(error instanceof Error ? error.message : 'Could not sign out.');
      setSigningOut(false);
    }
  };

  const navPanel = (collapsed: boolean) => (
    <nav className={`app-nav${collapsed ? ' app-nav--compact' : ''}`} aria-label="Main">
      <div className="app-nav__brand">{collapsed ? 'CH' : 'Collaboration Hub'}</div>
      <Menu
        className="app-nav__menu"
        mode="inline"
        inlineCollapsed={collapsed}
        items={SECTIONS.map(({ key, icon, label }) => ({ key, icon, label }))}
        selectedKeys={[active.key]}
        onClick={({ key }) => {
          setDrawerOpen(false);
          void navigate(key);
        }}
      />
      <div className="app-nav__account">
        {!collapsed && (
          <div className="app-nav__email" title={account.email}>
            {account.email}
          </div>
        )}
        <Button
          type="text"
          size="small"
          icon={<LogoutOutlined />}
          loading={signingOut}
          onClick={signOut}
          aria-label="Sign out"
        >
          {!collapsed && 'Sign out'}
        </Button>
      </div>
    </nav>
  );

  return (
    <Layout className="app-shell" hasSider>
      <Sider width={232} collapsedWidth={56} collapsed={compact} className="app-shell__sider" theme="light" trigger={null}>
        {navPanel(compact)}
      </Sider>
      <Layout className="app-shell__main">
        <header className="app-mobilebar">
          <Button
            type="text"
            icon={<MenuOutlined />}
            aria-label="Open navigation"
            onClick={() => setDrawerOpen(true)}
          />
          <span className="app-mobilebar__brand">Collaboration Hub</span>
          <span className="app-mobilebar__active">{active.label}</span>
        </header>
        <Content className="app-shell__content">
          {/* A new screen starts without the previous one's error. */}
          <ErrorBoundary key={pathname.split('/')[1]}>
            <Suspense fallback={<div className="app-shell__loading" role="status"><Spin /> Loading…</div>}>
              <Outlet />
            </Suspense>
          </ErrorBoundary>
        </Content>
      </Layout>
      <Drawer
        className="app-drawer"
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        placement="left"
        width={264}
        title="Navigation"
      >
        {navPanel(false)}
      </Drawer>
    </Layout>
  );
}
