import React, { useLayoutEffect } from 'react';
import ReactDOM from 'react-dom/client';
import { ConfigProvider } from 'antd';
import App from './App';
import { AccountGate } from './features/account/AccountGate';
import { applyPalette } from './app/palette';
import { appTheme } from './app/theme';
import { systemColorScheme, useColorScheme } from './app/useColorScheme';
import './styles/globals.css';

// Before the first paint, so that a dark screen never flashes light.
applyPalette(systemColorScheme());
// Messages shown from outside the React tree follow the theme too.
ConfigProvider.config({
  holderRender: (children) => (
    <ConfigProvider theme={appTheme(systemColorScheme())}>{children}</ConfigProvider>
  ),
});

function Root() {
  const scheme = useColorScheme();
  useLayoutEffect(() => applyPalette(scheme), [scheme]);
  return (
    <ConfigProvider theme={appTheme(scheme)}>
      <AccountGate>{(signOut) => <App signOut={signOut} />}</AccountGate>
    </ConfigProvider>
  );
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>,
);
