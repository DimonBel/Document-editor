import { useState, useCallback, useRef } from 'react';
import { Button, Tooltip, Avatar, Tag, Dropdown, Drawer, Tabs, type MenuProps } from 'antd';
import { PlayCircleOutlined, LoadingOutlined, TeamOutlined, SaveOutlined, FilePdfOutlined, FileWordOutlined, FileTextOutlined, DownOutlined, DownloadOutlined, UnorderedListOutlined, ShareAltOutlined } from '@ant-design/icons';
import { EditorView } from '@codemirror/view';
import { useLatexExport } from '../features/latex/workspace/useLatexExport';
import { useLatexPreview } from '../features/latex/preview/useLatexPreview';
import { LatexPreviewPanel } from '../features/latex/preview/LatexPreviewPanel';
import { usePaneLayout } from '../features/latex/workspace/usePaneLayout';
import { LatexRoomDialogs } from '../features/latex/collaboration/LatexRoomDialogs';
import { useLatexRoom } from '../features/latex/collaboration/useLatexRoom';
import { OutlinePanel } from '../features/latex/OutlinePanel';
import { TEMPLATES } from '../features/latex/editor/templates';
import { ShareDialog } from '../features/sharing/ShareDialog';
import { LatexSourcePanel } from '../features/latex/editor/LatexSourcePanel';
import '../styles/latex/editor.css';
import '../styles/latex/preview.css';
import '../styles/latex/workspace.css';

export function LaTeXEditorPage({ onBack }: { onBack: () => void }) {
  const [source, setSource] = useState(TEMPLATES[0].source);
  const { status, setStatus, errorMsg, setErrorMsg, hasCompiled, setHasCompiled, iframeRef, compile } = useLatexPreview(source);
  /** CodeMirror EditorView, set via the onCreateEditor callback. */
  const cmViewRef = useRef<EditorView | null>(null);
  const { workspaceRef, editorRatio, mobileView, setMobileView, startResize, endResize, onDividerKeyDown } = usePaneLayout();
  const [outlineOpen, setOutlineOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);

  const { roomId, currentRoomName, clientName, elements, connected, remoteUsersList,
    showRoomModal, setShowRoomModal, showCommitModal, setShowCommitModal, roomName, setRoomName,
    rooms, loadingRooms, sendSourceUpdate, handleSourceUpdate, fetchRooms, handleJoinRoom,
    handleCreateRoom, handleLeaveRoom, handleCommit } = useLatexRoom(source, setSource, setStatus, setHasCompiled);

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

  const applyTemplate = (template: { source: string }) => {
    const newSource = template.source;
    setSource(newSource);
    setStatus('idle');
    setErrorMsg(null);
    setHasCompiled(false);
    if (roomId) {
      sendSourceUpdate(newSource);
    }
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
  }, []);

  const showExport = status === 'success' || exporting;
  const editorBasis = `calc(${(editorRatio * 100).toFixed(2)}% - ${(editorRatio * 202).toFixed(2)}px)`;

  return (
    <div className="ltx-page">
      <header className="ltx-header">
        <div className="ltx-header__left">
          <Button className="ltx-back" onClick={onBack}>← Workspace</Button>
          <h1 className="ltx-title">LaTeX Editor</h1>
          {roomId && (
            <Tag className="ltx-room-tag">{currentRoomName}</Tag>
          )}
        </div>

        <div className="ltx-header__right">
          {connected && <Tag color="green" className="ltx-connected-tag">Connected</Tag>}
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

          <Tooltip title={roomId ? 'Leave room' : 'Join or create room'}>
            <Button
              className="ltx-room-btn"
              icon={<TeamOutlined />}
              onClick={() => {
                fetchRooms();
                setShowRoomModal(true);
              }}
              aria-label={roomId ? 'Leave room' : 'Join room'}
            >
              <span className="ltx-btn-label">{roomId ? 'Leave room' : 'Join room'}</span>
            </Button>
          </Tooltip>

          {roomId && (
            <Button icon={<ShareAltOutlined />} onClick={() => setShareOpen(true)} aria-label="Share room">
              <span className="ltx-btn-label">Share</span>
            </Button>
          )}

          {roomId && (
            <Tooltip title="Commit all changes">
              <Button
                icon={<SaveOutlined />}
                type="primary"
                ghost
                onClick={() => setShowCommitModal(true)}
                disabled={elements.length === 0 && source === TEMPLATES[0].source}
                aria-label={`Commit (${elements.length})`}
              >
                <span className="ltx-btn-label">Commit ({elements.length})</span>
              </Button>
            </Tooltip>
          )}

          {showExport && (
            <Dropdown menu={{ items: exportItems }} trigger={['click']}>
              <Button
                className="ltx-export-btn"
                icon={exporting ? <LoadingOutlined spin /> : <DownloadOutlined />}
                aria-label="Export PDF"
                title="Export as PDF or DOCX"
              >
                <span className="ltx-btn-label">{exporting ? 'Exporting…' : 'Export PDF'}</span>
              </Button>
            </Dropdown>
          )}

          <Button type="primary"
            icon={status === 'compiling' ? <LoadingOutlined /> : <PlayCircleOutlined />}
            disabled={status === 'compiling'} onClick={compile} aria-label="Compile">
            <span className="ltx-btn-label">Compile</span>
          </Button>
        </div>
      </header>

      {roomId && (
        <div className="ltx-collab-bar">
          <span className="ltx-collab-label">Collaborators:</span>
          <Avatar style={{ backgroundColor: '#2f5d4a', marginRight: 4 }}>{clientName.charAt(0).toUpperCase()}</Avatar>
          <span style={{ marginRight: 8 }}>{clientName} (you)</span>
          {remoteUsersList.map((user) => (
            <span key={user.name} style={{ marginRight: 8 }}>
              <Avatar style={{ backgroundColor: user.color || '#8a837a' }}>{user.name.charAt(0).toUpperCase()}</Avatar>
              {' '}{user.name}
            </span>
          ))}
          {remoteUsersList.length === 0 && <span className="ltx-collab-empty">No other collaborators yet</span>}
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

        <LatexSourcePanel source={source} editorBasis={editorBasis} onSourceChange={handleSourceUpdate}
          onInsert={insertAtCursor} onCreateEditor={(view) => { cmViewRef.current = view; }} />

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

      {roomId && (
        <ShareDialog kind="room" id={roomId} open={shareOpen} onClose={() => setShareOpen(false)} />
      )}

      <LatexRoomDialogs
        showRoomModal={showRoomModal} setShowRoomModal={setShowRoomModal}
        showCommitModal={showCommitModal} setShowCommitModal={setShowCommitModal}
        roomId={roomId} currentRoomName={currentRoomName} roomName={roomName}
        setRoomName={setRoomName} rooms={rooms} loadingRooms={loadingRooms}
        handleLeaveRoom={handleLeaveRoom} handleCreateRoom={handleCreateRoom}
        handleJoinRoom={handleJoinRoom} handleCommit={handleCommit}
        clientName={clientName} source={source} annotationCount={elements.length}
      />
    </div>
  );
}
