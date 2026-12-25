import { useEffect, useState, type ReactNode } from 'react';
import { Alert, Button, Card, Form, Input, Spin, Typography } from 'antd';
import { accountApi, type Account, type Credentials } from '../../core/api/accountApi';
import { useDocStore } from '../../store/docStore';
import { useLatexStore } from '../../store/latexStore';
import { useRoomStore } from '../../store/roomStore';
import { AccountContext } from './accountContext';
import '../../styles/account.css';

interface AccountGateProps {
  children: (signOut: () => Promise<void>) => ReactNode;
}

export function AccountGate({ children }: AccountGateProps) {
  const [account, setAccount] = useState<Account | null | undefined>(undefined);
  const [sessionFailed, setSessionFailed] = useState(false);
  const [sessionCheck, setSessionCheck] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    accountApi.session(controller.signal).then(setAccount).catch(() => {
      if (!controller.signal.aborted) setSessionFailed(true);
    });
    return () => controller.abort();
  }, [sessionCheck]);

  function clearAccount() {
    useDocStore.getState().leaveDoc();
    useRoomStore.getState().leaveRoom();
    useLatexStore.getState().leaveLatexRoom();
    useLatexStore.setState({ commits: [] });
    setAccount(null);
  }

  useEffect(() => {
    window.addEventListener('editor-session-expired', clearAccount);
    return () => window.removeEventListener('editor-session-expired', clearAccount);
  }, []);

  async function signOut() {
    await accountApi.logout();
    clearAccount();
  }

  if (account) {
    return <AccountContext.Provider value={account}>{children(signOut)}</AccountContext.Provider>;
  }

  return (
    <main className="account-layout">
      <div className="account-brand">Collaboration Hub</div>
      <Card className="account-card">
        {sessionFailed ? (
          <div className="account-status" role="alert">
            <Typography.Title level={3} className="account-action-title">Sign in</Typography.Title>
            <Alert type="error" message="Could not reach the account service." showIcon />
            <Button onClick={() => {
              setSessionFailed(false);
              setSessionCheck(attempt => attempt + 1);
            }}>Try again</Button>
          </div>
        ) : account === undefined ? (
          <div className="account-status" role="status">
            <Spin />
            <span>Checking your session…</span>
          </div>
        ) : (
          <AccountForm onSuccess={setAccount} />
        )}
      </Card>
    </main>
  );
}

function AccountForm({ onSuccess }: { onSuccess: (account: Account) => void }) {
  const [register, setRegister] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [form] = Form.useForm<Credentials>();
  const submitLabel = register ? 'Create account' : 'Sign in';

  async function submit({ email, password }: Credentials) {
    setError(null);
    setSubmitting(true);
    try {
      const account = await accountApi.authenticate(register ? 'register' : 'login', {
        email: email.trim(),
        password,
      });
      form.resetFields(['password']);
      onSuccess(account);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Could not complete the request.');
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <>
      <Typography.Title level={3} className="account-action-title">{submitLabel}</Typography.Title>
      {error && <Alert className="account-error" type="error" message={error} showIcon />}
      <Form form={form} layout="vertical" onFinish={submit} requiredMark={false} disabled={submitting}>
        <Form.Item name="email" label="Email" rules={[
          { required: true, message: 'Enter your email address.' },
          { type: 'email', transform: (value: string | undefined) => value?.trim(), message: 'Enter a valid email address.' },
        ]}>
          <Input type="email" autoComplete="username" maxLength={254} />
        </Form.Item>
        <Form.Item name="password" label="Password" rules={[
          { required: true, message: 'Enter your password.' },
          { validator: (_, value: string | undefined) => {
            if (!register || !value) return Promise.resolve();
            const bytes = new TextEncoder().encode(value).length;
            if (bytes >= 8 && bytes <= 128) return Promise.resolve();
            return Promise.reject(new Error('Use a password between 8 and 128 bytes.'));
          } },
        ]}>
          <Input.Password autoComplete={register ? 'new-password' : 'current-password'} maxLength={128} />
        </Form.Item>
        <Button type="primary" htmlType="submit" loading={submitting} block>{submitLabel}</Button>
      </Form>
      <div className="account-alt">
        <Typography.Text type="secondary">
          {register ? 'Already have an account?' : 'New here?'}
        </Typography.Text>
        <Button type="link" disabled={submitting} onClick={() => {
          setRegister(!register);
          setError(null);
          form.resetFields(['password']);
        }}>{register ? 'Sign in' : 'Create account'}</Button>
      </div>
    </>
  );
}
