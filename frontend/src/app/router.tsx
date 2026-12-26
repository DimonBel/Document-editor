import { lazy } from 'react';
import { createBrowserRouter, Navigate } from 'react-router';
import { DocumentsPage } from '../pages/DocumentsPage';
import { WhiteboardLobbyPage } from '../pages/WhiteboardLobbyPage';
import { WorkspacePage } from '../pages/WorkspacePage';
import { AppShell } from './AppShell';

// The editors carry the heavy libraries, so each is loaded when first opened.
const DocEditorPage = lazy(() => import('../pages/DocEditorPage').then((m) => ({ default: m.DocEditorPage })));
const WhiteboardPage = lazy(() => import('../pages/WhiteboardPage').then((m) => ({ default: m.WhiteboardPage })));
const LaTeXEditorPage = lazy(() => import('../pages/LaTeXEditorPage').then((m) => ({ default: m.LaTeXEditorPage })));

export const router = createBrowserRouter([
  {
    element: <AppShell />,
    children: [
      { index: true, element: <WorkspacePage /> },
      { path: 'documents', element: <DocumentsPage /> },
      { path: 'doc/:docId', element: <DocEditorPage /> },
      { path: 'whiteboard', element: <WhiteboardLobbyPage /> },
      { path: 'room/:roomId', element: <WhiteboardPage /> },
      { path: 'latex', element: <LaTeXEditorPage /> },
      { path: 'latex/:roomId', element: <LaTeXEditorPage /> },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
]);
