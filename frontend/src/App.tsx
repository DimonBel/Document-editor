import { useState } from 'react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { RouterProvider } from 'react-router';
import { router } from './app/router';
import { SignOutContext } from './features/account/accountContext';

/** Mounted only while signed in, so cached data never outlives the account. */
export default function App({ signOut }: { signOut: () => Promise<void> }) {
  const [queryClient] = useState(() => new QueryClient({
    defaultOptions: { queries: { retry: 1 } },
  }));

  return (
    <QueryClientProvider client={queryClient}>
      <SignOutContext.Provider value={signOut}>
        <RouterProvider router={router} />
      </SignOutContext.Provider>
    </QueryClientProvider>
  );
}
