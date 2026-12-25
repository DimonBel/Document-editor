export interface Account {
  id: string;
  email: string;
}

export interface Credentials {
  email: string;
  password: string;
}

type AccountAction = 'login' | 'register';

async function authenticate(action: AccountAction, credentials: Credentials): Promise<Account> {
  const response = await fetch(`/auth/${action}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(credentials),
  });
  if (response.ok) return response.json() as Promise<Account>;

  switch (response.status) {
    case 400:
    case 422:
      throw new Error('Check your email address and password.');
    case 401:
      throw new Error('Email or password is incorrect.');
    case 409:
      throw new Error('An account already exists for this email. Sign in to continue.');
    case 429:
      throw new Error('Too many attempts. Wait a moment and try again.');
    default:
      throw new Error('The account service is unavailable. Try again shortly.');
  }
}

export const accountApi = {
  authenticate,
  async session(signal: AbortSignal): Promise<Account | null> {
    const response = await fetch('/auth/session', { signal, cache: 'no-store' });
    if (response.status === 401) return null;
    if (!response.ok) throw new Error('The account service is unavailable. Try again shortly.');
    return response.json() as Promise<Account>;
  },
  async logout(): Promise<void> {
    const response = await fetch('/auth/logout', { method: 'POST' });
    if (!response.ok && response.status !== 401) {
      throw new Error('Could not sign out. Try again.');
    }
  },
};
