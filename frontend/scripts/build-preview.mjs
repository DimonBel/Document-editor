// Builds public/preview/ for the LaTeX preview and the browser PDF export.
//
// The preview runs in a sandboxed frame with an opaque origin, and browsers
// block such a frame from requesting anything from a server on a local address.
// latex-preview.html is therefore one self-contained file: scripts, styles and
// fonts inline, with each script allowed by its hash and nothing else.
import { createHash } from 'node:crypto';
import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const katex = `${root}node_modules/katex/dist`;
const output = `${root}public/preview`;

// The HTML parser turns CRLF into LF, so hashes must be computed on LF text.
const read = async (path) => (await readFile(path, 'utf8')).replace(/\r\n?/g, '\n');

async function inlineFonts(css) {
  const source = /src:url\(fonts\/([\w-]+)\.woff2\)\s*format\("woff2"\)(?:,url\([^)]*\)\s*format\("[^"]*"\))*/g;
  const names = [...css.matchAll(source)].map((match) => match[1]);
  const fonts = new Map(await Promise.all(names.map(async (name) => [
    name, (await readFile(`${katex}/fonts/${name}.woff2`)).toString('base64'),
  ])));
  const inlined = css.replace(source,
    (_, name) => `src:url(data:font/woff2;base64,${fonts.get(name)}) format("woff2")`);
  if (names.length === 0 || /url\((?!data:)/.test(inlined)) {
    throw new Error('katex.min.css has a font reference that was not inlined');
  }
  return inlined;
}

const scripts = await Promise.all([
  `${katex}/katex.min.js`,
  `${katex}/contrib/auto-render.min.js`,
  `${root}node_modules/dompurify/dist/purify.min.js`,
  `${root}preview-frame/latex-to-html.js`,
  `${root}preview-frame/preview.js`,
].map(read));

for (const script of scripts) {
  // Either sequence would change where the HTML parser ends the element.
  if (/<\/script|<!--[\s\S]*<script/i.test(script)) {
    throw new Error('A preview script cannot be inlined safely');
  }
}

const hashes = scripts
  .map((script) => `'sha256-${createHash('sha256').update(script).digest('base64')}'`)
  .join(' ');
const policy = `default-src 'none'; script-src ${hashes}; style-src 'unsafe-inline'; `
  + 'font-src data:; img-src data:';
const styles = [
  await inlineFonts(await read(`${katex}/katex.min.css`)),
  await read(`${output}/preview.css`),
];

const page = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${policy}">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>LaTeX preview</title>
${styles.map((style) => `<style>${style}</style>`).join('\n')}
</head>
<body>
<div id="out"></div>
${scripts.map((script) => `<script>${script}</script>`).join('\n')}
</body>
</html>
`;

// The export renders in a same-origin frame, which loads these as files.
await rm(`${output}/vendor`, { recursive: true, force: true });
await mkdir(`${output}/vendor`, { recursive: true });
await cp(`${katex}/katex.min.css`, `${output}/vendor/katex.min.css`);
await cp(`${katex}/fonts`, `${output}/vendor/fonts`, { recursive: true });
await writeFile(`${output}/latex-preview.html`, page);
