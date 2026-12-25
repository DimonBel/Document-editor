import type { RefObject } from 'react';
import { Button, Tooltip, message } from 'antd';
import { CopyOutlined, FileTextOutlined, WarningOutlined } from '@ant-design/icons';

// The LaTeX preview iframe is loaded as a same-origin static file
// (frontend/public/latex-preview.html) so we can address it with a
// concrete origin instead of '*'. This satisfies CodeQL's
// js/wildcard-postmessage check on both the parent and iframe sides.
const PREVIEW_IFRAME_SRC = `${import.meta.env.BASE_URL}latex-preview.html`.replace(/\/+/g, '/');


type Props = {
  iframeRef: RefObject<HTMLIFrameElement>;
  hasCompiled: boolean;
  status: string;
  errorMsg: string | null;
};

export function LatexPreviewPanel({ iframeRef, hasCompiled, status, errorMsg }: Props) {
  return (
        <div className="ltx-panel ltx-panel--preview">
          <div className="ltx-panel__label">
            Preview
          </div>
          {!hasCompiled ? (
            <div className="ltx-empty">
              <FileTextOutlined className="ltx-empty__icon" aria-hidden />
              <p>Press <kbd>Ctrl+Enter</kbd> or click <strong>Compile</strong></p>
              <p className="ltx-empty__sub">Math via KaTeX · no install needed</p>
            </div>
          ) : status === 'error' && errorMsg ? (
            <ErrorPanel text={errorMsg} />
          ) : null}
          <iframe
            ref={iframeRef}
            className="ltx-iframe"
            src={PREVIEW_IFRAME_SRC}
            sandbox="allow-scripts allow-modals allow-same-origin"
            title="LaTeX Preview"
            style={{ display: hasCompiled && !(status === 'error' && errorMsg) ? 'block' : 'none' }}
          />
        </div>
  );
}

function ErrorPanel({ text }: { text: string }) {
  const copy = () => { navigator.clipboard.writeText(text); message.success('Copied'); };
  return (
    <div className="ltx-error">
      <div className="ltx-error__bar">
        <WarningOutlined /><span>Error</span>
        <Tooltip title="Copy error"><Button size="small" icon={<CopyOutlined />} onClick={copy} aria-label="Copy error" /></Tooltip>
      </div>
      <pre className="ltx-error__log">{text}</pre>
    </div>
  );
}