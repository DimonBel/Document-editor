// Two people, each in their own browser, and the few API calls that set up
// what they work on.
import { test as base, expect, type BrowserContext, type Page } from '@playwright/test';

export { expect };

export interface Person {
  email: string;
  page: Page;
}

interface Account {
  email: string;
  state: Awaited<ReturnType<BrowserContext['storageState']>>;
}

export const test = base.extend<{ ada: Person; ben: Person }, { accounts: [Account, Account] }>({
  accounts: [async ({ playwright }, use, workerInfo) => {
    const baseURL = workerInfo.project.use.baseURL!;
    const register = async (name: string): Promise<Account> => {
      const api = await playwright.request.newContext({ baseURL, extraHTTPHeaders: { Origin: baseURL } });
      const email = `${name}-${crypto.randomUUID()}@example.test`;
      const response = await api.post('/auth/register', {
        data: { email, password: crypto.randomUUID() },
      });
      expect(response.status(), await response.text()).toBe(201);
      const state = await api.storageState();
      await api.dispose();
      return { email, state };
    };
    await use([await register('ada'), await register('ben')]);
  }, { scope: 'worker' }],

  ada: async ({ browser, accounts }, use) => {
    const context = await browser.newContext({ storageState: accounts[0].state });
    await use({ email: accounts[0].email, page: await context.newPage() });
    await context.close();
  },
  ben: async ({ browser, accounts }, use) => {
    const context = await browser.newContext({ storageState: accounts[1].state });
    await use({ email: accounts[1].email, page: await context.newPage() });
    await context.close();
  },
});

/** A request as the signed-in person, from the application's own origin. */
async function send(person: Person, method: 'POST' | 'DELETE', path: string, data?: unknown) {
  const origin = test.info().project.use.baseURL!;
  const response = await person.page.request.fetch(path, {
    method, data, headers: { Origin: origin },
  });
  expect(response.ok(), `${method} ${path}: ${response.status()}`).toBeTruthy();
  return response;
}

const DOCUMENTS = '/api/v1/doc-service/api/documents';
const ROOMS = '/api/v1/room-service/api/rooms';

async function share(owner: Person, other: Person, collection: string, body: unknown) {
  const id: string = (await (await send(owner, 'POST', collection, body)).json()).id;
  const invited = await send(owner, 'POST', `${collection}/${id}/members`, { email: other.email });
  const member: string = (await invited.json()).user_id;
  return {
    id,
    revoke: () => send(owner, 'DELETE', `${collection}/${id}/members/${member}`),
  };
}

export const sharedDocument = (owner: Person, other: Person) =>
  share(owner, other, DOCUMENTS, { title: 'Shared by the tests' });

export const sharedRoom = (owner: Person, other: Person) =>
  share(owner, other, ROOMS, { name: 'Shared by the tests' });
