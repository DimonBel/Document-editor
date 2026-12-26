// Two people editing the same thing at the same time: the place where work was
// lost before.
import type { Locator, Page } from '@playwright/test';
import { expect, sharedDocument, sharedRoom, test, type Person } from './people';

const saved = (page: Page) => expect(page.getByRole('status').filter({ hasText: 'Saved' })).toBeVisible();

/** The text in an editor, without the other person's cursor and name in it. */
const written = (editor: Locator) => editor.evaluate((element) => {
  const copy = element.cloneNode(true) as Element;
  copy.querySelectorAll('.collaboration-carets__caret, .cm-ySelectionCaret').forEach((caret) => caret.remove());
  return (copy.textContent ?? '').replaceAll('\u2060', '');
});

const ADA = ' alpha bravo charlie';
const BEN = ' delta echo foxtrot';

/**
 * Both start typing at once in the same empty line. Both must end up with the
 * same text, holding every word and not one character more.
 */
async function typeTogether(ada: Person, ben: Person, editor: (page: Page) => Locator) {
  await editor(ada.page).click();
  await ada.page.keyboard.type('start');
  await ada.page.keyboard.press('Enter');
  await expect(editor(ben.page)).toContainText('start');
  await editor(ben.page).click();
  await ben.page.keyboard.press('Control+End');

  await Promise.all([
    ada.page.keyboard.type(ADA, { delay: 30 }),
    ben.page.keyboard.type(BEN, { delay: 30 }),
  ]);

  for (const { page } of [ada, ben]) {
    for (const word of ['start', 'alpha', 'bravo', 'charlie', 'delta', 'echo', 'foxtrot']) {
      await expect(editor(page)).toContainText(word);
    }
    await saved(page);
  }
  await expect(async () => {
    const text = await written(editor(ada.page));
    expect(text).toBe(await written(editor(ben.page)));
    expect(text).toHaveLength('start'.length + ADA.length + BEN.length);
  }).toPass();
}

async function openBoth(ada: Person, ben: Person, path: string) {
  await Promise.all([ada.page.goto(path), ben.page.goto(path)]);
  await saved(ada.page);
  await saved(ben.page);
}

test('a document keeps what both people type, also after a reload', async ({ ada, ben }) => {
  const { id } = await sharedDocument(ada, ben);
  await openBoth(ada, ben, `/doc/${id}`);
  const editor = (page: Page) => page.locator('.ProseMirror');

  await typeTogether(ada, ben, editor);

  await ben.page.reload();
  await expect(editor(ben.page)).toContainText('alpha bravo charlie');
  await expect(editor(ben.page)).toContainText('delta echo foxtrot');
});

test('LaTeX source keeps what both people type', async ({ ada, ben }) => {
  const { id } = await sharedRoom(ada, ben);
  await openBoth(ada, ben, `/latex/${id}`);
  const editor = (page: Page) => page.getByRole('textbox', { name: 'LaTeX source' });

  await typeTogether(ada, ben, editor);
});

test('a whiteboard shows each person the shapes of both, also after a reload', async ({ ada, ben }) => {
  const { id } = await sharedRoom(ada, ben);
  await openBoth(ada, ben, `/room/${id}`);
  const board = (page: Page, objects: number) =>
    page.getByLabel(`Whiteboard drawing with ${objects} objects`);
  const draw = async (page: Page, tool: string, x: number) => {
    await page.getByRole('button', { name: tool }).click();
    const box = (await page.getByLabel(/^Whiteboard drawing with/).boundingBox())!;
    await page.mouse.move(box.x + x, box.y + 150);
    await page.mouse.down();
    await page.mouse.move(box.x + x + 90, box.y + 230, { steps: 5 });
    await page.mouse.up();
  };

  await draw(ada.page, 'Rectangle (R)', 150);
  await expect(board(ben.page, 1)).toBeVisible();
  await draw(ben.page, 'Ellipse (E)', 400);
  await expect(board(ada.page, 2)).toBeVisible();
  await saved(ben.page);

  await ada.page.reload();
  await expect(board(ada.page, 2)).toBeVisible();
});

test('a removed member is put out of the open document at once', async ({ ada, ben }) => {
  const { id, revoke } = await sharedDocument(ada, ben);
  await openBoth(ada, ben, `/doc/${id}`);

  await revoke();

  await expect(ben.page.getByText('Your access was removed.')).toBeVisible();
  await expect(ben.page).not.toHaveURL(new RegExp(id));
});
