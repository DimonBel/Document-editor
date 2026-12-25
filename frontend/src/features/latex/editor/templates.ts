export const TEMPLATES: { label: string; source: string }[] = [
  {
    label: 'Article',
    source: `\\documentclass{article}
\\usepackage{amsmath}

\\title{My Document}
\\author{Author Name}
\\date{\\today}

\\begin{document}
\\maketitle

\\section{Introduction}
Hello, \\LaTeX! Press \\textbf{Ctrl+Enter} to compile.

\\section{Mathematics}
The quadratic formula:
\\begin{equation}
  x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}
\\end{equation}

Euler's identity: $e^{i\\pi} + 1 = 0$

\\section{Lists}
\\begin{itemize}
  \\item First item
  \\item Second item
  \\item Third item
\\end{itemize}

\\end{document}`,
  },
  {
    label: 'Math',
    source: `\\documentclass{article}
\\usepackage{amsmath, amssymb}

\\begin{document}

\\section*{Math Examples}

Inline: $a^2 + b^2 = c^2$

Display:
\\[ \\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2} \\]

Aligned equations:
\\begin{align}
  f(x) &= x^2 + 2x + 1 \\\\
       &= (x+1)^2
\\end{align}

\\end{document}`,
  },
  {
    label: 'Table',
    source: `\\documentclass{article}

\\begin{document}

\\section*{Results}

\\begin{tabular}{|l|c|c|}
  \\hline
  Name  & Score & Grade \\\\
  \\hline
  Alice & 95    & A \\\\
  Bob   & 82    & B \\\\
  Carol & 91    & A \\\\
  \\hline
\\end{tabular}

\\end{document}`,
  },
  {
    label: 'Theorem',
    source: `\\documentclass{article}
\\usepackage{amsmath}

\\begin{document}

\\section*{Pythagorean Theorem}

\\textbf{Theorem.}
For a right triangle with legs $a$, $b$ and hypotenuse $c$:
\\[ a^2 + b^2 = c^2 \\]

\\textbf{Proof.}
Consider the square with side $(a+b)$. \\qquad $\\square$

\\end{document}`,
  },
];
