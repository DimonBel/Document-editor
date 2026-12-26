import type { RefObject } from 'react';
import { Button, Tooltip, message } from 'antd';
import { CopyOutlined, FileTextOutlined, WarningOutlined } from '@ant-design/icons';

// The preview renders text written by other people. It runs in a sandbox
// without "allow-same-origin", so even a sanitizer bypass cannot reach the
// application, its cookies or its API.
const PREVIEW_IFRAME_SRC = `${import.meta.env.BASE_URL}preview/latex-preview.html`.replace(/\/+/g, '/');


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
            sandbox="allow-scripts"
            title="LaTeX Preview"
            style={{ display: hasCompiled && !(status === 'error' && errorMsg) ? 'block' : 'none' }}
          />
        </div>
  );
}

function ErrorPanel({ text }: { text: string }) {
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      message.success('Copied');
    } catch {
      message.error('Could not copy. Select the message and copy it yourself.');
    }
  };
  return (
    <div className="ltx-error" role="alert">
      <div className="ltx-error__bar">
        <WarningOutlined /><span>Error</span>
        <Tooltip title="Copy error"><Button size="small" icon={<CopyOutlined />} onClick={copy} aria-label="Copy error" /></Tooltip>
      </div>
      <pre className="ltx-error__log">{text}</pre>
    </div>
  );
}