import DOMPurify from 'dompurify';
import { compileLaTeX } from '../../core/api/latexApi';

/** Wraps the preview's markup in a document styled like the preview itself. */
function printDocument(body: string): string {
  const assets = `${import.meta.env.BASE_URL}preview/`.replace(/\/+/g, '/');
  // The frame that produced this markup is untrusted, so sanitize it again.
  const clean = DOMPurify.sanitize(body);
  return `<!DOCTYPE html><html><head><meta charset="UTF-8">
<link rel="stylesheet" href="${assets}vendor/katex.min.css">
<link rel="stylesheet" href="${assets}preview.css">
</head><body>${clean}</body></html>`;
}

export async function renderBrowserPdf(html: string): Promise<void> {
  const [{ default: html2canvas }, { jsPDF }] = await Promise.all([
    import('html2canvas'),
    import('jspdf'),
  ]);
  const hidden = document.createElement('iframe');
  hidden.style.cssText = 'position:fixed;left:-9999px;top:0;width:820px;height:1px;border:none;visibility:hidden';
  hidden.setAttribute('sandbox', 'allow-same-origin');
  document.body.appendChild(hidden);

  try {
    await new Promise<void>((resolve, reject) => {
      const timer = window.setTimeout(() => reject(new Error('PDF preview timed out')), 15000);
      hidden.onload = () => {
        window.clearTimeout(timer);
        resolve();
      };
      hidden.srcdoc = printDocument(html);
    });
    const document = hidden.contentDocument;
    if (!document) throw new Error('Sandbox iframe produced no document');
    // MathML is KaTeX's screen-reader copy; on a canvas it would print twice.
    document.querySelectorAll('.katex-mathml').forEach((node) => node.remove());
    await document.fonts.ready;
    const body = document.body;
    body.style.margin = '0';
    const fullHeight = body.scrollHeight;
    hidden.style.height = `${fullHeight}px`;
    const canvas = await html2canvas(body, {
      scale: 2,
      useCORS: true,
      backgroundColor: '#ffffff',
      windowWidth: 820,
      width: 820,
      height: fullHeight,
    });
    const pageWidth = 595;
    const pageHeight = 842;
    const imageHeight = Math.round((canvas.height / canvas.width) * pageWidth);
    const image = canvas.toDataURL('image/png');
    const pdf = new jsPDF({ unit: 'pt', format: 'a4' });
    for (let offset = 0; offset < imageHeight; offset += pageHeight) {
      if (offset > 0) pdf.addPage();
      pdf.addImage(image, 'PNG', 0, -offset, pageWidth, imageHeight);
    }
    pdf.save('document.pdf');
  } finally {
    hidden.remove();
  }
}

export function triggerDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function exportServerPdf(source: string) {
  const result = await compileLaTeX(source);
  if (result.ok) triggerDownload(result.pdfBlob, 'document.pdf');
  return result;
}

export async function exportDocx(source: string): Promise<void> {
  const response = await fetch('/api/v1/latex-service/api/latex/to-docx', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ source }),
  });
  if (response.status === 401) window.dispatchEvent(new Event('editor-session-expired'));
  if (!response.ok) {
    const problem = await response.json().catch(() => null);
    throw new Error(problem?.detail ?? `Backend returned ${response.status}`);
  }
  if (!response.headers.get('Content-Type')?.startsWith(
    'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  )) {
    throw new Error('DOCX export is unavailable in this build.');
  }
  triggerDownload(await response.blob(), 'document.docx');
}
