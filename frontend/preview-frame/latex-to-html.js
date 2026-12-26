/* Converts the LaTeX subset shown in the live preview into HTML.
 *
 * Everything that comes from the source is HTML-escaped before any markup is
 * added, so "<" in the text stays a "<" and cannot open a tag. The caller
 * still passes the result through DOMPurify.
 *
 * A classic script (no module syntax): the preview frame has an opaque origin
 * and cannot load modules. */
(function (root) {
  'use strict';

  function escapeHtml(text) {
    return text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function today() {
    return new Date().toLocaleDateString('en-US', { year: 'numeric', month: 'long', day: 'numeric' });
  }

  // Each pattern captures an environment's optional argument and its content.
  var ENVIRONMENTS = {
    itemize: /\\begin\{itemize\}(\{[^}]*\})?([\s\S]*?)\\end\{itemize\}/g,
    enumerate: /\\begin\{enumerate\}(\{[^}]*\})?([\s\S]*?)\\end\{enumerate\}/g,
    description: /\\begin\{description\}(\{[^}]*\})?([\s\S]*?)\\end\{description\}/g,
    tabular: /\\begin\{tabular\}(\{[^}]*\})?([\s\S]*?)\\end\{tabular\}/g,
    abstract: /\\begin\{abstract\}(\{[^}]*\})?([\s\S]*?)\\end\{abstract\}/g,
    quote: /\\begin\{quote\}(\{[^}]*\})?([\s\S]*?)\\end\{quote\}/g,
    quotation: /\\begin\{quotation\}(\{[^}]*\})?([\s\S]*?)\\end\{quotation\}/g
  };

  function processEnv(src, env, render) {
    return src.replace(ENVIRONMENTS[env], function (_, args, content) { return render(content, args || ''); });
  }

  function listItems(content) {
    return content.split(/\\item\b/).filter(function (item) { return item.trim(); });
  }

  // Placeholders use a control character that cannot be typed into the editor,
  // so user text can never be mistaken for one.
  var MARK = '\u0001';

  function latexToHtml(source) {
    var stash = [];
    function keep(html) {
      stash.push(html);
      return MARK + (stash.length - 1) + MARK;
    }
    var src = source.split(MARK).join('');

    // 1. Verbatim first: "%" and "$" inside it are ordinary characters.
    src = src.replace(/\\begin\{verbatim}([\s\S]*?)\\end\{verbatim}/g, function (_, code) {
      return keep('<pre>' + escapeHtml(code) + '</pre>');
    });

    // 2. Comments: a "%" that is not escaped (an even number of backslashes).
    src = src.replace(/(^|[^\\])((?:\\\\)*)%.*$/gm, '$1$2');

    // 3. Math is set aside untouched, for KaTeX.
    function display(tex) { return keep('$$' + escapeHtml(tex) + '$$'); }
    function inline(tex) { return keep('$' + escapeHtml(tex) + '$'); }
    src = src.replace(/\\begin\{(equation|gather|multline)\*?}([\s\S]*?)\\end\{\1\*?}/g,
      function (_, env, tex) { return display(tex); });
    src = src.replace(/\\begin\{align\*?}([\s\S]*?)\\end\{align\*?}/g,
      function (_, tex) { return display('\\begin{aligned}' + tex + '\\end{aligned}'); });
    src = src.replace(/\\\[([\s\S]*?)\\\]/g, function (_, tex) { return display(tex); });
    src = src.replace(/\$\$([\s\S]*?)\$\$/g, function (_, tex) { return display(tex); });
    src = src.replace(/\\\(([\s\S]*?)\\\)/g, function (_, tex) { return inline(tex); });
    src = src.replace(/(^|[^\\])((?:\\\\)*)\$((?:\\.|[^$\\\n])+?)\$/gm,
      function (_, before, slashes, tex) { return before + slashes + inline(tex); });

    // 4. From here on the text is HTML-safe.
    src = escapeHtml(src);

    var title = '', author = '', date = '';
    src = src.replace(/\\title\{([^}]*)\}/g, function (_, t) { title = t; return ''; });
    src = src.replace(/\\author\{([^}]*)}/, function (_, a) { author = a; return ''; });
    src = src.replace(/\\date\{([^}]*)}/, function (_, d) { date = d === '\\today' ? today() : d; return ''; });

    var documentBody = src.match(/\\begin\{document\}([\s\S]*?)\\end\{document\}/);
    var body = documentBody ? documentBody[1] : src;

    body = body.replace(/\\maketitle/g, MARK + 'title' + MARK);
    body = body.replace(/\\(documentclass|usepackage|geometry|pagestyle|thispagestyle|setlength|renewcommand|newcommand|newtheorem|theoremstyle|DeclareMathOperator|providecommand|RequirePackage)\b[^\n]*/g, '');

    ['itemize', 'enumerate'].forEach(function (env) {
      var tag = env === 'itemize' ? 'ul' : 'ol';
      body = processEnv(body, env, function (content) {
        return '<' + tag + '>' + listItems(content).map(function (item) {
          return '<li>' + item.trim() + '</li>';
        }).join('') + '</' + tag + '>';
      });
    });
    body = processEnv(body, 'description', function (content) {
      return '<dl>' + listItems(content).map(function (item) {
        var labelled = item.match(/^\[([^\]]*)\]([\s\S]*)/);
        return labelled
          ? '<dt><strong>' + labelled[1] + '</strong></dt><dd>' + labelled[2].trim() + '</dd>'
          : '<dd>' + item.trim() + '</dd>';
      }).join('') + '</dl>';
    });
    body = processEnv(body, 'tabular', function (content) {
      var rows = content.replace(/\\hline/g, '').split(/\\\\/)
        .map(function (row) { return row.trim(); }).filter(Boolean);
      return '<table>' + rows.map(function (row, index) {
        var tag = index === 0 ? 'th' : 'td';
        // "&amp;" separates cells; "\&amp;" is a literal ampersand.
        var cells = row.replace(/\\&amp;/g, MARK + 'amp' + MARK).split('&amp;');
        return '<tr>' + cells.map(function (cell) {
          return '<' + tag + '>' + cell.split(MARK + 'amp' + MARK).join('&amp;').trim() + '</' + tag + '>';
        }).join('') + '</tr>';
      }).join('') + '</table>';
    });
    body = processEnv(body, 'abstract', function (c) {
      return '<div class="abstract"><strong>Abstract.</strong> ' + c.trim() + '</div>';
    });
    body = processEnv(body, 'quote', function (c) { return '<blockquote>' + c.trim() + '</blockquote>'; });
    body = processEnv(body, 'quotation', function (c) { return '<blockquote>' + c.trim() + '</blockquote>'; });
    body = body.replace(/\\begin\{center}([\s\S]*?)\\end\{center}/g, '<div style="text-align:center">$1</div>');
    body = body.replace(/\\begin\{flushleft}([\s\S]*?)\\end\{flushleft}/g, '$1');
    body = body.replace(/\\begin\{flushright}([\s\S]*?)\\end\{flushright}/g, '<div style="text-align:right">$1</div>');

    var wrappers = [
      [/\\chapter\*?\{([^}]*)}/g, '<h1>$1</h1>'],
      [/\\section\*?\{([^}]*)}/g, '<h2>$1</h2>'],
      [/\\subsection\*?\{([^}]*)}/g, '<h3>$1</h3>'],
      [/\\subsubsection\*?\{([^}]*)}/g, '<h4>$1</h4>'],
      [/\\paragraph\*?\{([^}]*)}/g, '<strong>$1</strong> '],
      [/\\textbf\{([^}]*)}/g, '<strong>$1</strong>'],
      [/\\(?:textit|emph)\{([^}]*)}/g, '<em>$1</em>'],
      [/\\underline\{([^}]*)}/g, '<u>$1</u>'],
      [/\\texttt\{([^}]*)}/g, '<code>$1</code>'],
      [/\\(?:textrm|text)\{([^}]*)}/g, '$1'],
      [/\{\\bf\s+([\s\S]*?)\}/g, '<strong>$1</strong>'],
      [/\{\\it\s+([\s\S]*?)\}/g, '<em>$1</em>'],
      [/\{\\tt\s+([\s\S]*?)\}/g, '<code>$1</code>'],
      [/\\LaTeX\b/g, 'L<sup>A</sup>T<sub>E</sub>X'],
      [/\\TeX\b/g, 'T<sub>E</sub>X'],
      [/\\today\b/g, today()],
      [/---/g, '\u2014'],
      [/--/g, '\u2013'],
      [/``/g, '\u201C'],
      [/''/g, '\u201D'],
      [/\\qquad\b/g, '\u2003\u2003'],
      [/\\quad\b/g, '\u2003'],
      [/\\,/g, '\u2009'],
      [/\\;/g, '\u2004'],
      [/~/g, '\u00A0'],
      [/\\footnote\{([^}]*)}/g, '<sup title="$1">\u2020</sup>'],
      [/\\label\{[^}]*}/g, ''],
      [/\\ref\{([^}]*)}/g, '[ref]'],
      [/\\cite\{([^}]*)}/g, '[$1]'],
      [/\\url\{([^}]*)}/g, '<a href="$1">$1</a>'],
      [/\\href\{([^}]*)\}\{([^}]*)}/g, '<a href="$1">$2</a>'],
      [/\\\\(\[[^\]]*\])?/g, '<br>'],
      [/\\newline\b/g, '<br>'],
      [/\\par\b/g, '\n\n'],
      [/\\noindent\b/g, ''],
      [/\\smallskip\b/g, '<div style="height:.3em"></div>'],
      [/\\bigskip\b/g, '<div style="height:1.2em"></div>'],
      [/\\vspace\{[^}]*}/g, '<div style="height:.8em"></div>'],
      [/\\hspace\{[^}]*}/g, ' '],
      [/\\(?:clearpage|newpage)\b/g, '<hr>'],
      [/\\(?:tableofcontents|listoffigures|listoftables|bibliography|bibliographystyle|printbibliography|appendix|frontmatter|mainmatter|backmatter|centering|raggedright|raggedleft|normalsize|small|large|Large|LARGE|huge|Huge|tiny|footnotesize|normalfont|rmfamily|sffamily|ttfamily|bfseries|itshape|upshape|mdseries)\b(\{[^}]*\})?/g, ''],
      // Escaped special characters last, once no command can consume them.
      [/\\&amp;/g, '&amp;'],
      [/\\([%$#_{}])/g, '$1']
    ];
    wrappers.forEach(function (rule) { body = body.replace(rule[0], rule[1]); });

    body = body.replace(/\n\s*\n/g, '</p><p>');
    var html = '<p>' + body.trim() + '</p>';

    var titleBlock = '';
    if (title) titleBlock += '<h1>' + title + '</h1>';
    if (author) titleBlock += '<p class="author">' + author + '</p>';
    if (date) titleBlock += '<p class="date">' + date + '</p>';
    if (titleBlock) titleBlock += '<hr>';
    html = html.split(MARK + 'title' + MARK).join(titleBlock);

    var placeholder = new RegExp(MARK + '(\\d+)' + MARK, 'g');
    // Title fields may hold placeholders of their own, so restore twice.
    function restore(_, index) { return stash[Number(index)]; }
    html = html.replace(placeholder, restore).replace(placeholder, restore);

    html = html.replace(/<p>\s*<\/p>/g, '');
    html = html.replace(/<p>(\s*<(?:h[1-6]|ul|ol|dl|table|div|blockquote|hr|pre))/g, '$1');
    html = html.replace(/(<\/(?:h[1-6]|ul|ol|dl|table|div|blockquote|pre)>|<hr>)\s*<\/p>/g, '$1');
    return html;
  }

  root.latexToHtml = latexToHtml;
})(typeof window !== 'undefined' ? window : globalThis);
