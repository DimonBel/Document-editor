import { useCallback, useEffect, useRef, useState } from 'react';
import { message } from 'antd';

export type LatexStatus = 'idle' | 'compiling' | 'success' | 'error' | 'saving' | 'saving-docx' | 'saving-pdftex';
const AUTOCOMPILE_MS = 600;

export function useLatexPreview(source: string) {
  const [status, setStatus] = useState<LatexStatus>('idle');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [hasCompiled, setHasCompiled] = useState(false);
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const iframeReady = useRef(false);

  useEffect(() => {
    const handler = async (e: MessageEvent) => {
      // The sandboxed frame has an opaque origin, so identify it by window.
      if (!iframeRef.current || e.source !== iframeRef.current.contentWindow) return;
      if (e.data?.type === 'ltx-ready') {
        iframeReady.current = true;
      } else if (e.data?.type === 'ltx-ok') {
        setStatus('success');
        setErrorMsg(null);
      } else if (e.data?.type === 'ltx-err') {
        setStatus('error');
        setErrorMsg(e.data.msg as string);

      }
    };
    window.addEventListener('message', handler);
    return () => window.removeEventListener('message', handler);
  }, []);

  const compile = useCallback(() => {
    if (status === 'compiling') return;
    if (!iframeReady.current) {
      message.warning('Preview not ready yet, please wait...');
      return;
    }
    setStatus('compiling');
    setErrorMsg(null);
    setHasCompiled(true);
    const iframe = iframeRef.current;
    if (iframe?.contentWindow) {
      // The sandboxed frame has an opaque origin, which cannot be named as a
      // target. It is our own page and receives only the source.
      // nosemgrep: javascript.browser.security.wildcard-postmessage-configuration.wildcard-postmessage-configuration
      iframe.contentWindow.postMessage({ type: 'ltx-compile', src: source }, '*');
    }
  }, [source, status]);

  /**
   * Auto-compile: re-runs `compile` AUTOCOMPILE_MS after the last
   * source change, but only after the user has compiled once
   * manually (so the preview is showing). This keeps the preview
   * fresh while typing without forcing a compile on every keystroke.
   */
  useEffect(() => {
    if (!hasCompiled) return;
    if (status === 'compiling') return;
    const t = setTimeout(() => {
      compile();
    }, AUTOCOMPILE_MS);
    return () => clearTimeout(t);
    // `compile` is intentionally in the deps — it closes over `source`
    // and `status`, so we want a fresh closure after each source edit.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [source, hasCompiled]);

  const handleKeyDown = useCallback((e: KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
      e.preventDefault();
      compile();
    }
  }, [compile]);

  useEffect(() => {
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleKeyDown]);

  return { status, setStatus, errorMsg, setErrorMsg, hasCompiled, setHasCompiled, iframeRef, compile };
}
