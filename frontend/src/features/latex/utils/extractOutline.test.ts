import { describe, expect, it } from 'vitest';
import { extractOutline } from './extractOutline';

describe('extractOutline', () => {
  it('reports each heading with its level and line', () => {
    const source = [
      '\\section{Intro}',
      'text',
      '\\subsection*{The \\emph{details}}',
      '% \\section{commented out}',
      '\\subsubsection {More}',
    ].join('\n');

    expect(extractOutline(source)).toEqual([
      { level: 1, title: 'Intro', line: 1 },
      { level: 2, title: 'The \\emph{details}', line: 3 },
      { level: 3, title: 'More', line: 5 },
    ]);
  });
});
