import React from 'react';
import ReactDOM from 'react-dom/client';
import { ConfigProvider } from 'antd';
import App from './App';
import { AccountGate } from './features/account/AccountGate';
import { appTheme } from './app/theme';
import './styles/globals.css';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ConfigProvider theme={appTheme}>
      <AccountGate>{signOut => <App signOut={signOut} />}</AccountGate>
    </ConfigProvider>
  </React.StrictMode>,
);
