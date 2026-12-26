// The converter is a classic script that puts `latexToHtml` on the global object.
import './latex-to-html.js';
import { describe, expect, it } from 'vitest';

const convert = (source) => globalThis.latexToHtml(source);

describe('latexToHtml', () => {
  it('keeps markup from the source as text', () => {
    const html = convert('<img src=x onerror=alert(1)> \\textbf{<b>}');

    expect(html).not.toContain('<img');
    expect(html).toContain('&lt;img');
    expect(html).toContain('<strong>&lt;b&gt;</strong>');
  });

  it('drops comments but keeps an escaped percent sign', () => {
    const html = convert('50\\% done % a note');

    expect(html).toContain('50% done');
    expect(html).not.toContain('a note');
  });

  it('sets math aside for KaTeX without reading it as text', () => {
    const html = convert('$a < b$ and \\[x_1 -- y\\]');

    expect(html).toContain('$a &lt; b$');
    expect(html).toContain('$$x_1 -- y$$');
  });

  it('splits table cells on "&" but not on "\\&"', () => {
    const html = convert('\\begin{tabular}{ll} a \\& b & c \\end{tabular}');

    expect(html).toContain('<th>a &amp; b</th><th>c</th>');
  });

  it('puts the title block where \\maketitle stands', () => {
    const html = convert('\\title{Report}\\begin{document}\\maketitle Text\\end{document}');

    expect(html).toContain('<h1>Report</h1>');
    expect(html).toContain('Text');
  });
});
