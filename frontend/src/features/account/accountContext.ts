import { createContext, useContext } from 'react';
import type { Account } from '../../core/api/accountApi';

export const AccountContext = createContext<Account | null>(null);

export function useAccount(): Account {
  const account = useContext(AccountContext);
  if (!account) throw new Error('No signed-in account');
  return account;
}
