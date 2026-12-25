import { lazy, Suspense } from 'react';
import { Typography } from 'antd';
// Per #157: the heavy editor + whiteboard + LaTeX pages are each
// split into their own chunk via `React.lazy`. The home view, the
// cabinet selectors, and the API clients remain in the initial
// bundle, so a visitor who only opens the home page pays for
// neither react-konva (whiteboard), CodeMirror (LaTeX) nor TipTap
// (doc editor).
// `React.lazy` expects a module with a `default` export. Our page
// modules use named exports, so we adapt via `.then(...)`.
const WhiteboardPage = lazy(() => import('./pages/WhiteboardPage').then(m => ({ default: m.WhiteboardPage })));
const DocEditorPage = lazy(() => import('./pages/DocEditorPage').then(m => ({ default: m.DocEditorPage })));
const LaTeXEditorPage = lazy(() => import('./pages/LaTeXEditorPage').then(m => ({ default: m.LaTeXEditorPage })));
import { DocSelector } from './features/doc/DocSelector';
import { RoomSelector } from './features/room/RoomSelector';
import { ErrorBoundary } from './shared/components/ErrorBoundary';
import { AppShell } from './app/AppShell';
import { useWorkspaceNavigation } from './app/useWorkspaceNavigation';
import { WorkspacePage } from './pages/WorkspacePage';

/** Inline placeholder rendered while a lazy chunk loads. */
const EditorFallback = () => (
  <div
    role="status"
    aria-live="polite"
    style={{
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      height: '100%',
      minHeight: '50vh',
      color: 'var(--color-neutral-500, #7d766d)',
      fontSize: 13,
    }}
  >
    Loading editor…
  </div>
);

export default function App({ signOut }: { signOut: () => Promise<void> }) {
  const { mode, loading, roomId, goToCabinet, goHome, goToRoomLobby, goToDoc, goToLatex, navigate, activeSection } = useWorkspaceNavigation();

  if (loading) {
    return (
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', height: '100vh' }}>
        <Typography.Text>Loading…</Typography.Text>
      </div>
    );
  }

  return (
    <AppShell active={activeSection} onNavigate={navigate} onSignOut={signOut}>
      <ErrorBoundary>
        {mode === 'home' && (
          <WorkspacePage
            onOpenDocument={goToDoc}
            onDocuments={goToCabinet}
            onWhiteboard={goToRoomLobby}
            onLatex={goToLatex}
          />
        )}
        {mode === 'room' && !roomId && <RoomSelector />}
        {mode === 'room' && roomId && (
          <Suspense fallback={<EditorFallback />}>
            <WhiteboardPage />
          </Suspense>
        )}
        {mode === 'doc-cabinet' && <DocSelector />}
        {mode === 'doc' && (
          <Suspense fallback={<EditorFallback />}>
            <DocEditorPage onBack={goToCabinet} />
          </Suspense>
        )}
        {mode === 'latex' && (
          <Suspense fallback={<EditorFallback />}>
            <LaTeXEditorPage onBack={goHome} />
          </Suspense>
        )}
      </ErrorBoundary>
    </AppShell>
  );
}
