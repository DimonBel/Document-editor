import { createContext, useContext } from 'react';
import type { Account } from '../../core/api/accountApi';

export const AccountContext = createContext<Account | null>(null);

export function useAccount(): Account {
  const account = useContext(AccountContext);
  if (!account) throw new Error('No signed-in account');
  return account;
}

export const SignOutContext = createContext<(() => Promise<void>) | null>(null);

export function useSignOut(): () => Promise<void> {
  const signOut = useContext(SignOutContext);
  if (!signOut) throw new Error('useSignOut is used outside the signed-in application');
  return signOut;
}
