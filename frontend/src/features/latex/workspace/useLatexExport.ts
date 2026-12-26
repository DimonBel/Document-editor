import { useCallback, useEffect, useRef, type Dispatch, type RefObject, type SetStateAction } from 'react';
import { message } from 'antd';
import { exportDocx, exportServerPdf, renderBrowserPdf } from '../latexExport';
import type { LatexStatus } from '../preview/useLatexPreview';

export function useLatexExport(source: string, iframeRef: RefObject<HTMLIFrameElement>,
  setStatus: Dispatch<SetStateAction<LatexStatus>>, setErrorMsg: Dispatch<SetStateAction<string | null>>) {
  const cancelPending = useRef<(() => void) | null>(null);
  const mounted = useRef(false);
  const exporting = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      cancelPending.current?.();
    };
  }, []);

  const savePdf = useCallback(async () => {
    if (exporting.current) return;
    const target = iframeRef.current?.contentWindow;
    if (!target) {
      message.error('Compile first, so there is a preview to save.');
      return;
    }
    exporting.current = true;
    setStatus('saving');
    setErrorMsg(null);
    const requestId = `${Date.now()}-${Math.random()}`;
    try {
      const html = await new Promise<string>((resolve, reject) => {
        const cleanup = () => {
          window.clearTimeout(timer);
          window.removeEventListener('message', receive);
          cancelPending.current = null;
        };
        const timer = window.setTimeout(() => {
          cleanup();
          reject(new Error('Preview timed out'));
        }, 15000);
        cancelPending.current = () => {
          cleanup();
          reject(new Error('Export cancelled'));
        };
        function receive(event: MessageEvent) {
          if (event.source !== target || event.data?.requestId !== requestId) return;
          if (event.data.type !== 'ltx-export-html' && event.data.type !== 'ltx-export-error') return;
          cleanup();
          if (event.data.type === 'ltx-export-error') reject(new Error(event.data.msg));
          else resolve(event.data.html as string);
        }
        window.addEventListener('message', receive);
        try {
          // The sandboxed frame has an opaque origin, which cannot be named.
          // nosemgrep: javascript.browser.security.wildcard-postmessage-configuration.wildcard-postmessage-configuration
          target.postMessage({ type: 'ltx-export', src: source, requestId }, '*');
        } catch (error) {
          cleanup();
          reject(error);
        }
      });
      await renderBrowserPdf(html);
      if (mounted.current) setStatus('success');
    } catch (err) {
      if (mounted.current) {
        message.error(`Failed to generate PDF: ${err instanceof Error ? err.message : 'unknown error'}`);
        setStatus('error');
      }
    } finally {
      exporting.current = false;
    }
  }, [source, iframeRef, setStatus, setErrorMsg]);

  /**
   * Compile the LaTeX source on the backend with a real pdflatex
   * install and download the produced PDF. Requires pdflatex on the
   * server PATH (texlive on Linux, MiKTeX on Windows). Falls back to a
   * clear error message if the binary isn't installed.
   */
  const savePdfTex = useCallback(async () => {
    if (exporting.current) return;
    exporting.current = true;
    const snapshot = source;
    setStatus('saving-pdftex');
    setErrorMsg(null);

    try {
      const result = await exportServerPdf(snapshot);
      if (result.ok) {
        setStatus('success');
        return;
      }

      console.error('pdflatex compile failed:', result.error);
      setErrorMsg(result.log || result.error);
      setStatus('error');
      if (/pdflatex not found/i.test(result.error)) {
        message.error(
          'Server-side pdflatex is not installed. Install texlive (Linux) or MiKTeX (Windows), or use "Save as PDF" for a browser-only export.',
          6,
        );
      } else {
        message.error(`pdflatex compile failed: ${result.error}`, 6);
      }
    } finally {
      exporting.current = false;
    }
  }, [source, setStatus, setErrorMsg]);

  const saveDocx = useCallback(async () => {
    if (exporting.current) return;
    exporting.current = true;
    // Snapshot the source up-front so a compile that finishes mid-export
    // can't mutate the buffer we send to the backend.
    const snapshot = source;
    setStatus('saving-docx');
    setErrorMsg(null);

    try {
      await exportDocx(snapshot);
      setStatus('success');
    } catch (err) {
      console.error('DOCX export failed:', err);
      message.error(
        `Failed to generate DOCX: ${err instanceof Error ? err.message : 'backend unreachable'}`,
      );
      setStatus('error');
    } finally {
      exporting.current = false;
    }
  }, [source, setStatus, setErrorMsg]);

  return { savePdf, savePdfTex, saveDocx };
}
