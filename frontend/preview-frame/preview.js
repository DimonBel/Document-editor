/* The preview frame. It is sandboxed without "allow-same-origin", so it has no
 * access to the application, its cookies or its storage. It only receives the
 * LaTeX source from the parent and renders it. */
(function () {
  'use strict';

  var out = document.getElementById('out');

  var PURIFY = {
    ALLOWED_TAGS: [
      'p', 'div', 'span', 'br', 'hr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
      'strong', 'b', 'em', 'i', 'u', 'code', 'pre', 'blockquote',
      'ul', 'ol', 'li', 'dl', 'dt', 'dd', 'table', 'thead', 'tbody', 'tr', 'th', 'td',
      'sup', 'sub', 'a'
    ],
    ALLOWED_ATTR: ['class', 'style', 'title', 'href', 'colspan', 'rowspan']
  };

  // The frame's own origin is opaque, but the application serves this page, so
  // the page's URL names the only origin to talk to.
  var APP_ORIGIN = new URL(window.location.href).origin;

  function reply(message) {
    window.parent.postMessage(message, APP_ORIGIN);
  }

  function render(source) {
    out.innerHTML = window.DOMPurify.sanitize(window.latexToHtml(source), PURIFY);
    window.renderMathInElement(out, {
      delimiters: [
        { left: '$$', right: '$$', display: true },
        { left: '$', right: '$', display: false }
      ],
      macros: {
        '\\R': '\\mathbb{R}',
        '\\N': '\\mathbb{N}',
        '\\Z': '\\mathbb{Z}',
        '\\qed': '\\square'
      },
      throwOnError: false,
      errorColor: '#c0392b'
    });
  }

  window.addEventListener('message', function (event) {
    if (event.origin !== APP_ORIGIN || event.source !== window.parent || !event.data) return;
    var data = event.data;
    if (data.type !== 'ltx-compile' && data.type !== 'ltx-export') return;
    try {
      render(data.src);
      if (data.type === 'ltx-export') {
        reply({ type: 'ltx-export-html', requestId: data.requestId, html: out.innerHTML });
      } else {
        reply({ type: 'ltx-ok' });
      }
    } catch (error) {
      out.textContent = String(error);
      reply(data.type === 'ltx-export'
        ? { type: 'ltx-export-error', requestId: data.requestId, msg: String(error) }
        : { type: 'ltx-err', msg: String(error) });
    }
  });

  reply({ type: 'ltx-ready' });
})();
