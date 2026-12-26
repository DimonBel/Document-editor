import { useState, useCallback, useEffect, useRef } from 'react';
import { useNavigate, useParams } from 'react-router';
import { Button, Dropdown, Drawer, message, Modal, Tabs, type MenuProps } from 'antd';
import { PlayCircleOutlined, LoadingOutlined, TeamOutlined, SaveOutlined, HistoryOutlined, FilePdfOutlined, FileWordOutlined, FileTextOutlined, DownOutlined, DownloadOutlined, UnorderedListOutlined, ShareAltOutlined } from '@ant-design/icons';
import { EditorView } from '@codemirror/view';
import { useLatexExport } from '../features/latex/workspace/useLatexExport';
import { useLatexPreview } from '../features/latex/preview/useLatexPreview';
import { LatexPreviewPanel } from '../features/latex/preview/LatexPreviewPanel';
import { usePaneLayout } from '../features/latex/workspace/usePaneLayout';
import { JoinRoomDialog, SaveVersionDialog } from '../features/latex/collaboration/LatexRoomDialogs';
import { VersionHistory } from '../features/latex/history/VersionHistory';
import { useRoom, useRoomActions } from '../features/room/queries';
import { useDocumentTitle } from '../app/useDocumentTitle';
import { ApiError } from '../core/api/roomsApi';
import { ItemMenu } from '../shared/components/ItemMenu';
import { StatusBadge } from '../shared/components/StatusBadge';
import { OutlinePanel } from '../features/latex/OutlinePanel';
import { TEMPLATES } from '../features/latex/editor/templates';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { LatexSourcePanel } from '../features/latex/editor/LatexSourcePanel';
import { useAccount } from '../features/account/accountContext';
import { useCollabSession } from '../core/collab/useCollabSession';
import { usePeers } from '../core/collab/presence';
import { replaceText, useSharedText } from '../core/collab/useShared';
import { useSoloDraft } from '../features/latex/editor/useSoloDraft';
import { PeerAvatars } from '../shared/components/PeerAvatars';
import '../styles/latex/editor.css';
import '../styles/latex/preview.css';
import '../styles/latex/workspace.css';

export function LaTeXEditorPage() {
  const { roomId } = useParams();
  const navigate = useNavigate();
  const { email, id: accountId } = useAccount();
  const draft = useSoloDraft(accountId, TEMPLATES[0].source);
  const { data: room, error: roomError } = useRoom(roomId);
  const { rename, remove } = useRoomActions();
  const leave = useCallback(() => void navigate('/latex', { replace: true }), [navigate]);
  const collab = useCollabSession('room', roomId ?? null, email, leave);
  const { session, synced } = collab;
  const peers = usePeers(session?.provider.awareness);
  const [joinOpen, setJoinOpen] = useState(false);
  const [saveOpen, setSaveOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const roomName = room?.name ?? 'Room';
  useDocumentTitle(roomId ? `${roomName} · LaTeX` : 'LaTeX');

  useEffect(() => {
    if (roomError instanceof ApiError && roomError.status === 404) {
      message.error('Room not found');
      leave();
    }
  }, [roomError, leave]);

  // In a room the editor shows the shared source, once it has arrived.
  const text = !roomId ? draft : synced ? session?.doc.getText('latex') : undefined;
  const source = useSharedText(text);
  const { status, setStatus, errorMsg, setErrorMsg, hasCompiled, setHasCompiled, iframeRef, compile } = useLatexPreview(source);
  /** CodeMirror EditorView, set via the onCreateEditor callback. */
  const cmViewRef = useRef<EditorView | null>(null);
  const { workspaceRef, editorRatio, mobileView, setMobileView, startResize, endResize, onDividerKeyDown } = usePaneLayout();
  const [outlineOpen, setOutlineOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  // A hook rather than Modal.confirm, so that the dialog follows the theme.
  const [modal, modalHolder] = Modal.useModal();

  // Another document: forget the previous preview.
  useEffect(() => {
    setStatus('idle');
    setErrorMsg(null);
    setHasCompiled(false);
  }, [roomId, setStatus, setErrorMsg, setHasCompiled]);

  const { savePdf, savePdfTex, saveDocx } = useLatexExport(source, iframeRef, setStatus, setErrorMsg);

  /**
   * Insert a LaTeX command at the current cursor position. Used by
   * the symbol palette. Falls back to appending to the source if the
   * CodeMirror view isn't mounted yet.
   */
  const insertAtCursor = useCallback((cmd: string) => {
    const view = cmViewRef.current;
    if (!view) return;
    const insert = `\\${cmd}`;
    const { from, to } = view.state.selection.main;
    view.dispatch({
      changes: { from, to, insert },
      selection: { anchor: from + insert.length },
    });
    view.focus();
  }, []);

  const loadTemplate = (template: { source: string }) => {
    if (!text) return;
    replaceText(text, template.source);
    setStatus('idle');
    setErrorMsg(null);
    setHasCompiled(false);
  };

  const applyTemplate = (template: { label: string; source: string }) => {
    if (!source.trim() || TEMPLATES.some((known) => known.source === source)) {
      loadTemplate(template);
      return;
    }
    modal.confirm({
      title: `Replace your text with the ${template.label} template?`,
      content: roomId ? 'Everyone in the room will see the change.' : 'You can undo it with Ctrl+Z.',
      okText: 'Replace',
      onOk: () => loadTemplate(template),
    });
  };

  const templateItems: MenuProps['items'] = TEMPLATES.map((template) => ({
    key: template.label,
    label: `Load ${template.label} template`,
    onClick: () => applyTemplate(template),
  }));

  const exporting = status === 'saving' || status === 'saving-docx' || status === 'saving-pdftex';
  const exportItems: MenuProps['items'] = [
    {
      key: 'browser-pdf',
      icon: <FilePdfOutlined />,
      label: 'Save as PDF',
      disabled: exporting,
      onClick: savePdf,
    },
    {
      key: 'server-pdf',
      icon: <FileTextOutlined />,
      label: 'Compile with LaTeX',
      disabled: exporting,
      onClick: savePdfTex,
    },
    {
      key: 'docx',
      icon: <FileWordOutlined />,
      label: 'Save as DOCX',
      disabled: exporting,
      onClick: saveDocx,
    },
  ];

  const jumpToLine = useCallback((line: number) => {
    const view = cmViewRef.current;
    if (!view) return;
    const safeLine = Math.min(Math.max(line, 1), view.state.doc.lines);
    const lineInfo = view.state.doc.line(safeLine);
    view.dispatch({
      selection: { anchor: lineInfo.from },
      effects: EditorView.scrollIntoView(lineInfo.from, { y: 'center' }),
    });
    view.focus();
    setMobileView('source');
  }, [setMobileView]);

  const editorBasis = `calc(${(editorRatio * 100).toFixed(2)}% - ${(editorRatio * 202).toFixed(2)}px)`;

  return (
    <div className="ltx-page">
      <header className="ltx-header">
        <div className="ltx-header__left">
          <h1 className="ltx-title">LaTeX Editor</h1>
          {roomId && (
            <>
              <span className="ltx-room-tag">{roomName}</span>
              {room && (
                <ItemMenu
                  kind="room"
                  name={room.name}
                  onRename={(next) => rename({ id: room.id, name: next })}
                  onDelete={room.role === 'owner' ? async () => {
                    await remove(room.id);
                    leave();
                  } : undefined}
                />
              )}
            </>
          )}
        </div>

        <div className="ltx-header__right">
          {roomId
            ? <StatusBadge state={collab} />
            : <span className="ltx-draft-note">Draft, kept in this browser</span>}
          <div className="ltx-compile-status" role="status">
            {status === 'success'   && <span className="ltx-badge ltx-badge--success">Compiled</span>}
            {status === 'error'     && <span className="ltx-badge ltx-badge--error">Error</span>}
            {status === 'compiling' && <span className="ltx-badge ltx-badge--loading"><LoadingOutlined spin /> Compiling…</span>}
          </div>

          <Button
            className="ltx-outline-toggle"
            icon={<UnorderedListOutlined />}
            onClick={() => setOutlineOpen(true)}
            aria-label="Open outline"
          >
            <span className="ltx-btn-label">Outline</span>
          </Button>

          <Dropdown menu={{ items: templateItems }} trigger={['click']}>
            <Button className="ltx-templates-btn" icon={<DownOutlined />} aria-label="Templates">
              <span className="ltx-btn-label">Templates</span>
            </Button>
          </Dropdown>

          <Button
            className="ltx-room-btn"
            icon={<TeamOutlined />}
            onClick={roomId ? leave : () => setJoinOpen(true)}
            aria-label={roomId ? 'Leave room' : 'Join or create room'}
          >
            <span className="ltx-btn-label">{roomId ? 'Leave room' : 'Join room'}</span>
          </Button>

          {roomId && (
            <>
              <Button icon={<ShareAltOutlined />} onClick={() => setShareOpen(true)} aria-label="Share room">
                <span className="ltx-btn-label">Share</span>
              </Button>
              <Button icon={<HistoryOutlined />} onClick={() => setHistoryOpen(true)} aria-label="Version history">
                <span className="ltx-btn-label">History</span>
              </Button>
              <Button
                icon={<SaveOutlined />}
                onClick={() => setSaveOpen(true)}
                disabled={!source.trim()}
                aria-label="Save version"
              >
                <span className="ltx-btn-label">Save version</span>
              </Button>
            </>
          )}

          <Dropdown menu={{ items: exportItems }} trigger={['click']}>
            <Button
              className="ltx-export-btn"
              icon={exporting ? <LoadingOutlined spin /> : <DownloadOutlined />}
              aria-label="Export"
              title="Export as PDF or DOCX"
              disabled={!source.trim()}
            >
              <span className="ltx-btn-label">{exporting ? 'Exporting…' : 'Export'}</span>
            </Button>
          </Dropdown>

          <Button type="primary"
            icon={status === 'compiling' ? <LoadingOutlined /> : <PlayCircleOutlined />}
            disabled={status === 'compiling'} onClick={compile} aria-label="Compile">
            <span className="ltx-btn-label">Compile</span>
          </Button>
        </div>
      </header>

      {roomId && (
        <div className="ltx-collab-bar">
          <span className="ltx-collab-label">In this room:</span>
          <PeerAvatars peers={peers} />
          {peers.length <= 1 && <span className="ltx-collab-empty">Nobody else yet</span>}
        </div>
      )}

      <Tabs
        className="ltx-mobile-tabs"
        activeKey={mobileView}
        onChange={(key) => setMobileView(key as 'source' | 'preview')}
        items={[
          { key: 'source', label: 'Source' },
          { key: 'preview', label: 'Preview' },
        ]}
      />

      <div
        ref={workspaceRef}
        className="ltx-workspace"
        data-mobile-view={mobileView}
      >
        <div className="ltx-panel ltx-panel--outline">
          <div className="ltx-panel__label">Outline</div>
          <OutlinePanel source={source} onJump={jumpToLine} />
        </div>

        <LatexSourcePanel text={text} awareness={roomId ? session?.provider.awareness : undefined}
          editorBasis={editorBasis} onInsert={insertAtCursor} onCreateEditor={(view) => { cmViewRef.current = view; }} />

        <div
          className="ltx-divider"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize source and preview panels"
          aria-valuemin={25}
          aria-valuemax={75}
          aria-valuenow={Math.round(editorRatio * 100)}
          tabIndex={0}
          onPointerDown={startResize}
          onPointerUp={endResize}
          onPointerCancel={endResize}
          onLostPointerCapture={endResize}
          onKeyDown={onDividerKeyDown}
        />

        <LatexPreviewPanel iframeRef={iframeRef} hasCompiled={hasCompiled} status={status} errorMsg={errorMsg} />
      </div>

      <Drawer
        className="ltx-outline-drawer"
        title="Outline"
        placement="right"
        width={280}
        open={outlineOpen}
        onClose={() => setOutlineOpen(false)}
      >
        <OutlinePanel
          source={source}
          onJump={(line) => {
            jumpToLine(line);
            setOutlineOpen(false);
          }}
        />
      </Drawer>

      {modalHolder}
      <JoinRoomDialog open={joinOpen} onClose={() => setJoinOpen(false)} onJoin={(id) => {
        setJoinOpen(false);
        void navigate(`/latex/${id}`);
      }} />
      {roomId && (
        <>
          <ShareDialog kind="room" id={roomId} open={shareOpen} onClose={() => setShareOpen(false)} />
          <SaveVersionDialog roomId={roomId} roomName={roomName} source={source}
            open={saveOpen} onClose={() => setSaveOpen(false)} />
          <VersionHistory roomId={roomId} open={historyOpen} onClose={() => setHistoryOpen(false)}
            onRestore={text ? (content) => replaceText(text, content) : undefined} />
        </>
      )}
    </div>
  );
}
