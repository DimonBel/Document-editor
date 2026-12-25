var katexReady = false;
var pendingSrc = null;
var parentOrigin = (window.location !== window.parent.location) ? window.location.origin : null;

// Same-origin iframe: send to the parent's origin. If this document has an
// opaque origin (for example the hidden srcdoc iframe used while exporting
// PDF), there is no valid target origin, so skip the notification.
function notifyParent(message) {
  var target = parentOrigin || window.location.origin;
  if (!target || target === 'null') return;
  parent.postMessage(message, target);
}

function onKaTeXReady() {
  katexReady = true;
  notifyParent({type:'ltx-ready'});
  if (pendingSrc !== null) { render(pendingSrc); pendingSrc = null; }
}

window.addEventListener('message', function(e) {
  if (!e.data) return;
  // Defence in depth: only accept messages from our own origin.
  if (e.origin !== window.location.origin) return;
  if (e.data.type === 'ltx-compile') {
    if (katexReady) render(e.data.src);
    else pendingSrc = e.data.src;
  } else if (e.data.type === 'ltx-export-html') {
    if (katexReady) render(e.data.src, e.data.requestId);
    else notifyParent({type:'ltx-export-error', requestId:e.data.requestId, msg:'Preview is not ready'});
  } else if (e.data.type === 'ltx-get-html') {
    notifyParent({type:'ltx-html', html: document.documentElement.outerHTML});
  }
});

function render(src, exportRequestId) {
  try {
    var raw = latexToHtml(src);
    // Per issue #150: the iframe loaded by the SPA was granted
    // `allow-same-origin`, so any HTML / <script> tags a collaborator
    // manages to inject into the LaTeX source would execute in the
    // application's origin. The converter below only emits a known
    // tag/attribute whitelist and strips everything else.
    var safe = sanitizePreviewHtml(raw);
    document.getElementById('out').innerHTML = safe;
    renderMathInElement(document.body, {
      delimiters: [
        {left:'$$',right:'$$',display:true},
        {left:'$',right:'$',display:false}
      ],
      macros: {
        "\\R": "\\mathbb{R}",
        "\\N": "\\mathbb{N}",
        "\\Z": "\\mathbb{Z}",
        "\\qed": "\\square"
      },
      throwOnError: false,
      errorColor: '#c0392b'
    });
    if (exportRequestId) notifyParent({type:'ltx-export-html', requestId:exportRequestId, html:document.documentElement.outerHTML});
    else notifyParent({type:'ltx-ok'});
  } catch(e) {
    document.getElementById('out').innerHTML =
      '<div class="error">'+escHtml(String(e))+'</div>';
    if (exportRequestId) notifyParent({type:'ltx-export-error', requestId:exportRequestId, msg:String(e)});
    else notifyParent({type:'ltx-err',msg:String(e)});
  }
}

// Strict HTML sanitiser for the preview iframe. Per issue #150:
// the iframe has `allow-same-origin`, so XSS here would be a
// whole-application compromise. We parse with the platform
// DOMParser, walk the resulting tree, drop everything not on the
// whitelist, strip event-handler attributes, and replace
// `javascript:` URLs.
var ALLOWED_TAGS = {
  P:true, DIV:true, SPAN:true, BR:true, HR:true,
  H1:true, H2:true, H3:true, H4:true, H5:true, H6:true,
  STRONG:true, B:true, EM:true, I:true, U:true,
  CODE:true, PRE:true, BLOCKQUOTE:true,
  UL:true, OL:true, LI:true, DL:true, DT:true, DD:true,
  TABLE:true, THEAD:true, TBODY:true, TR:true, TH:true, TD:true,
  SUP:true, SUB:true,
  // Math nodes are produced by the in-iframe KaTeX pass; we pass
  // them through so KaTeX can hydrate them.
  SPAN:true
};
var ALLOWED_ATTRS = {
  'class':true, 'style':true, 'title':true, 'id':true,
  'href':true, 'rel':true, 'target':true,
  'aria-label':true, 'aria-hidden':true, 'role':true,
  'colspan':true, 'rowspan':true,
  // KaTeX-injected attrs -- whitelist the read-only ones we have
  // seen in the wild.
  'data-semantic':true
};
var URL_SCHEMES = ['http:', 'https:', 'mailto:', 'tel:'];
function sanitizePreviewHtml(raw) {
  var doc = new DOMParser().parseFromString('<div id="__root__">'+raw+'</div>', 'text/html');
  walk(doc.getElementById('__root__'));
  return doc.getElementById('__root__').innerHTML;
}
function walk(node) {
  // Children-first so we can drop whole subtrees.
  var children = Array.from(node.childNodes);
  for (var i = 0; i < children.length; i++) {
    walk(children[i]);
    if (children[i].parentNode !== node) continue;  // already removed
    if (children[i].nodeType === 1) {
      var el = children[i];
      var tag = el.tagName.toLowerCase();
      if (!ALLOWED_TAGS[tag.toUpperCase()]) {
        // Unwrap disallowed elements: keep their text content.
        while (el.firstChild) node.insertBefore(el.firstChild, el);
        node.removeChild(el);
        continue;
      }
      // Strip event handlers + disallowed attributes.
      var attrs = Array.from(el.attributes);
      for (var j = 0; j < attrs.length; j++) {
        var a = attrs[j];
        var name = a.name.toLowerCase();
        if (name.indexOf('on') === 0) { el.removeAttribute(a.name); continue; }
        if (!ALLOWED_ATTRS[name]) { el.removeAttribute(a.name); continue; }
        if (name === 'href' || name === 'src') {
          var raw = String(a.value || '').trim();
          // Per issue #64 / CodeQL `incomplete-url-scheme-check`:
          // index-of checks miss `vbscript:`, `livescript:`, etc.
          // Use the URL constructor to parse the scheme exactly,
          // falling back to a strict leading-character check for the
          // rare cases where `new URL` throws (e.g. relative URLs).
          var scheme = '';
          try { scheme = new URL(raw, 'http://x/').protocol.toLowerCase(); } catch (e) {}
          if (!scheme) {
            var colon = raw.indexOf(':');
            if (colon > 0) scheme = raw.slice(0, colon).toLowerCase();
          }
          var blocked = scheme === 'javascript:' || scheme === 'data:' ||
                        scheme === 'vbscript:'  || scheme === 'livescript:' ||
                        scheme === 'mocha:'    || scheme.indexOf('data:') === 0;
          if (blocked) { el.removeAttribute(a.name); continue; }
          // Resolve relative URLs (`#anchor`, `/abs`) against our
          // scheme allowlist; everything else is rejected.
          var ok = URL_SCHEMES.some(function(s){ return scheme === s; });
          if (!ok && raw.charAt(0) !== '#' && raw.charAt(0) !== '/') {
            el.removeAttribute(a.name);
          }
        }
      }
    }
  }
}
function latexToHtml(src) {
  src = src.replace(/%[^\n]*/g, '');
  var title = '', author = '', date = '';
  src = src.replace(/\\title\{([^}]*)\}/g,  function(_,t){title=t;return '';});
  src = src.replace(/\\author\{([^}]*)}/, function(_,a){author=a;return '';});
  src = src.replace(/\\date\{([^}]*)}/, function(_,d){
    date = d==='\\today' ? new Date().toLocaleDateString('en-US',{year:'numeric',month:'long',day:'numeric'}) : d;
    return '';
  });
  var docMatch = src.match(/\\begin\{document\}([\s\S]*?)\\end\{document\}/);
  var body = docMatch ? docMatch[1] : src;
  var math = [];
  function saveMath(tex, display) {
    var id = '__M'+math.length+'__';
    math.push(display ? '$$'+tex+'$$' : '$'+tex+'$');
    return id;
  }
  body = body.replace(/\\begin\{equation\*?}([\s\S]*?)\\end\{equation\*?}/g,
    function(_,c){return saveMath(c,true);});
  body = body.replace(/\\begin\{align\*?}([\s\S]*?)\\end\{align\*?}/g,
    function(_,c){return saveMath('\\begin{aligned}'+c+'\\end{aligned}',true);});
  body = body.replace(/\\begin\{gather\*?}([\s\S]*?)\\end\{gather\*?}/g,
    function(_,c){return saveMath(c,true);});
  body = body.replace(/\\begin\{multline\*?}([\s\S]*?)\\end\{multline\*?}/g,
    function(_,c){return saveMath(c,true);});
  body = body.replace(/\\\[([\s\S]*?)\\\]/g,
    function(_,c){return saveMath(c,true);});
  body = body.replace(/\$\$([\s\S]*?)\$\$/g,
    function(_,c){return saveMath(c,true);});
  body = body.replace(/\\\(([\s\S]*?)\\\)/g,
    function(_,c){return saveMath(c,false);});
  // Inline $...$ math. No length cap (long equations were silently
  // truncated before) and $ preceded by an odd number of backslashes
  // is treated as a literal \$ escape, not as a math delimiter.
  body = body.replace(/((?:^|[^\\])(?:\\\\)*)\$([^\$\n]+?)\$/g,
    function(_, prefix, c){ return prefix + saveMath(c, false); });
  var verb = [];
  body = body.replace(/\\begin\{verbatim}([\s\S]*?)\\end\{verbatim}/g, function(_,c){
    var id='__V'+verb.length+'__';
    verb.push('<pre>'+escHtml(c)+'</pre>'); return id;
  });
  body = body.replace(/\\maketitle/g, '__TITLE__');
  body = body.replace(/\\(documentclass|usepackage|geometry|pagestyle|thispagestyle|setlength|renewcommand|newcommand|newtheorem|theoremstyle|DeclareMathOperator|providecommand|RequirePackage)\b[^\n]*/g,'');
  body = processEnv(body, 'itemize', function(c){
    return '<ul>'+c.split(/\\item\b/).filter(function(s){return s.trim();})
      .map(function(s){return '<li>'+s.trim()+'</li>';}).join('')+'</ul>';
  });
  body = processEnv(body, 'enumerate', function(c){
    return '<ol>'+c.split(/\\item\b/).filter(function(s){return s.trim();})
      .map(function(s){return '<li>'+s.trim()+'</li>';}).join('')+'</ol>';
  });
  body = processEnv(body, 'description', function(c){
    return '<dl>'+c.split(/\\item\b/).filter(function(s){return s.trim();})
      .map(function(s){
        var m=s.match(/^\[([^\]]*)\](.*)/s);
        return m ? '<dt><strong>'+m[1]+'</strong></dt><dd>'+m[2].trim()+'</dd>'
                 : '<dd>'+s.trim()+'</dd>';
      }).join('')+'</dl>';
  });
  body = processEnv(body, 'tabular', function(c){
    c = c.replace(/\\hline/g,'');
    var rows = c.split(/\\\\/).map(function(r){return r.trim();}).filter(Boolean);
    return '<table>'+rows.map(function(row,i){
      var cells = row.split('&').map(function(cell){return cell.trim();});
      var tag = i===0?'th':'td';
      return '<tr>'+cells.map(function(cell){
        return '<'+tag+'>'+cell+'</'+tag+'>';
      }).join('')+'</tr>';
    }).join('')+'</table>';
  });
  body = processEnv(body, 'abstract', function(c){
    return '<div style="margin:1.5em 3em;font-size:.95em"><strong>Abstract.</strong> '+c.trim()+'</div>';
  });
  body = processEnv(body, 'quote', function(c){return '<blockquote>'+c.trim()+'</blockquote>';});
  body = processEnv(body, 'quotation', function(c){return '<blockquote>'+c.trim()+'</blockquote>';});
  body = body.replace(/\\begin\{center}([\s\S]*?)\\end\{center}/g,'<div style="text-align:center">$1</div>');
  body = body.replace(/\\begin\{flushleft}([\s\S]*?)\\end\{flushleft}/g,'$1');
  body = body.replace(/\\begin\{flushright}([\s\S]*?)\\end\{flushright}/g,'<div style="text-align:right">$1</div>');
  body = body.replace(/\\chapter\*?\{([^}]*)}/g,'<h1>$1</h1>');
  body = body.replace(/\\section\*?\{([^}]*)}/g,'<h2>$1</h2>');
  body = body.replace(/\\subsection\*?\{([^}]*)}/g,'<h3>$1</h3>');
  body = body.replace(/\\subsubsection\*?\{([^}]*)}/g,'<h4>$1</h4>');
  body = body.replace(/\\paragraph\*?\{([^}]*)}/g,'<strong>$1</strong> ');
  body = body.replace(/\\textbf\{([^}]*)}/g,'<strong>$1</strong>');
  body = body.replace(/\\textit\{([^}]*)}/g,'<em>$1</em>');
  body = body.replace(/\\emph\{([^}]*)}/g,'<em>$1</em>');
  body = body.replace(/\\underline\{([^}]*)}/g,'<u>$1</u>');
  body = body.replace(/\\texttt\{([^}]*)}/g,'<code>$1</code>');
  body = body.replace(/\\textrm\{([^}]*)}/g,'$1');
  body = body.replace(/\\text\{([^}]*)}/g,'$1');
  // LaTeX 2.09 style {\bf ...}, {\it ...}, {\tt ...}. Match the
  // outer pair only and let the inner text fall through unchanged so
  // nested braces survive (e.g. {\bf {nested}}).
  body = body.replace(/\{\\bf\s+([\s\S]*?)\}/g, '<strong>$1</strong>');
  body = body.replace(/\{\\it\s+([\s\S]*?)\}/g, '<em>$1</em>');
  body = body.replace(/\{\\tt\s+([\s\S]*?)\}/g, '<code>$1</code>');
  body = body.replace(/\\LaTeX\b/g,'L<sup style="font-size:.7em">A</sup>T<sub style="font-size:.7em">E</sub>X');
  body = body.replace(/\\TeX\b/g,'T<sub style="font-size:.7em">E</sub>X');
  body = body.replace(/\\today\b/g, new Date().toLocaleDateString('en-US',{year:'numeric',month:'long',day:'numeric'}));
  body = body.replace(/---/g,'\u2014');
  body = body.replace(/--/g,'\u2013');
  body = body.replace(/``/g,'\u201C');
  body = body.replace(/''/g,'\u201D');
  body = body.replace(/\\qquad\b/g,'\u2003\u2003');
  body = body.replace(/\\quad\b/g,'\u2003');
  body = body.replace(/\\,/g,'\u2009');
  body = body.replace(/\\;/g,'\u2004');
  body = body.replace(/~~/g,'\u00A0');
  body = body.replace(/~/g,'\u00A0');
  body = body.replace(/\\%/g,'%');
  body = body.replace(/\\&/g,'&amp;');
  body = body.replace(/\\\$/g,'$');
  body = body.replace(/\\\{/g,'{');
  body = body.replace(/\\\}/g,'}');
  body = body.replace(/\\#/g,'#');
  body = body.replace(/\\_/g,'_');
  body = body.replace(/\\footnote\{([^}]*)}/g,'<sup title="$1">\u2020</sup>');
  body = body.replace(/\\label\{[^}]*}/g,'');
  body = body.replace(/\\ref\{([^}]*)}/g,'[ref]');
  body = body.replace(/\\cite\{([^}]*)}/g,'[$1]');
  body = body.replace(/\\url\{([^}]*)}/g,'<a href="$1">$1</a>');
  body = body.replace(/\\href\{([^}]*)\}\{([^}]*)}/g,'<a href="$1">$2</a>');
  body = body.replace(/\\\\(\[[^\]]*\])?/g,'<br>');
  body = body.replace(/\\newline\b/g,'<br>');
  body = body.replace(/\\par\b/g,'\n\n');
  body = body.replace(/\\noindent\b/g,'');
  body = body.replace(/\\smallskip\b/g,'<div style="height:.3em"></div>');
  body = body.replace(/\\bigskip\b/g,'<div style="height:1.2em"></div>');
  body = body.replace(/\\vspace\{[^}]*}/g,'<div style="height:.8em"></div>');
  body = body.replace(/\\hspace\{[^}]*}/g,' ');
  body = body.replace(/\\clearpage\b|\\newpage\b/g,'<hr style="border:none;margin:2em 0">');
  body = body.replace(/\\(tableofcontents|listoffigures|listoftables|bibliography|bibliographystyle|printbibliography|appendix|frontmatter|mainmatter|backmatter|centering|raggedright|raggedleft|normalsize|small|large|Large|LARGE|huge|Huge|tiny|footnotesize|normalfont|rmfamily|sffamily|ttfamily|bfseries|itshape|upshape|mdseries)\b\{[^}]*\}/g,'');
  body = body.replace(/\\(tableofcontents|listoffigures|listoftables|bibliography|bibliographystyle|printbibliography|appendix|frontmatter|mainmatter|backmatter|centering|raggedright|raggedleft|normalsize|small|large|Large|LARGE|huge|Huge|tiny|footnotesize|normalfont|rmfamily|sffamily|ttfamily|bfseries|itshape|upshape|mdseries)\b/g,'');
  body = body.replace(/\n\s*\n/g,'</p><p>');
  var html = '<p>'+body.trim()+'</p>';
  html = html.replace(/__M(\d+)__/g, function(_,i){return math[+i];});
  html = html.replace(/__V(\d+)__/g, function(_,i){return verb[+i];});
  var titleBlock = '';
  if (title) titleBlock += '<h1>'+title+'</h1>';
  if (author) titleBlock += '<p class="author">'+author+'</p>';
  if (date)   titleBlock += '<p class="date">'+date+'</p>';
  if (titleBlock) titleBlock += '<hr style="border:none;border-top:1px solid #ddd;margin:1em 0">';
  html = html.replace('__TITLE__', titleBlock);
  html = html.replace(/<p>\s*<\/p>/g,'');
  html = html.replace(/<p>(\s*<(?:h[1-6]|ul|ol|dl|table|div|blockquote|hr|pre))/g,'$1');
  html = html.replace(/(<\/(?:h[1-6]|ul|ol|dl|table|div|blockquote|hr|pre)>)\s*<\/p>/g,'$1');
  return html;
}
function processEnv(src, env, fn) {
  var re = new RegExp('\\\\begin\\{'+env+'\\}(\\{[^}]*\\})?([\\s\\S]*?)\\\\end\\{'+env+'\\}','g');
  return src.replace(re, function(_, args, content){ return fn(content, args||''); });
}
function escHtml(s){
  return s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
}

onKaTeXReady();
