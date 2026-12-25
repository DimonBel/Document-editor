export type CompileResult =
  | { ok: true; pdfBlob: Blob }
  | { ok: false; error: string; log: string };

export async function compileLaTeX(source: string): Promise<CompileResult> {
  try {
    const response = await fetch('/api/v1/latex-service/api/latex/compile', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/pdf' },
      body: JSON.stringify({ source }),
    });
    if (response.ok && response.headers.get('Content-Type')?.startsWith('application/pdf')) {
      return { ok: true, pdfBlob: await response.blob() };
    }
    if (response.status === 401) window.dispatchEvent(new Event('editor-session-expired'));
    const problem = await response.json().catch(() => null);
    return { ok: false, error: problem?.detail ?? `Server returned HTTP ${response.status}`, log: '' };
  } catch {
    return { ok: false, error: 'The LaTeX service could not be reached.', log: '' };
  }
}
