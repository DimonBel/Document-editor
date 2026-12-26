import { useCallback, useEffect, useState } from 'react';
import { Alert, Button, Form, Input, List, Modal, Popconfirm, Tag, message } from 'antd';
import { LinkOutlined } from '@ant-design/icons';
import { sharingApi, type Member, type ShareKind } from '../../core/api/sharingApi';
import { useAccount } from '../account/accountContext';

interface ShareDialogProps {
  kind: ShareKind;
  id: string;
  open: boolean;
  onClose: () => void;
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : 'The request could not be completed.';
}

/** Who can open a document or room, and inviting people to it by email. */
export function ShareDialog({ kind, id, open, onClose }: ShareDialogProps) {
  const account = useAccount();
  const [members, setMembers] = useState<Member[]>([]);
  const [loading, setLoading] = useState(false);
  const [inviting, setInviting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [form] = Form.useForm<{ email: string }>();
  const isOwner = members.some((member) => member.user_id === account.id && member.role === 'owner');

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setMembers(await sharingApi.list(kind, id));
      setError(null);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setLoading(false);
    }
  }, [kind, id]);

  useEffect(() => {
    if (!open) return;
    setMembers([]);
    void refresh();
  }, [open, refresh]);

  const invite = async ({ email }: { email: string }) => {
    setInviting(true);
    setError(null);
    try {
      await sharingApi.invite(kind, id, email.trim());
      form.resetFields();
      await refresh();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setInviting(false);
    }
  };

  const remove = async (member: Member) => {
    try {
      await sharingApi.remove(kind, id, member.user_id);
      await refresh();
    } catch (failure) {
      setError(errorText(failure));
    }
  };

  const copyLink = async () => {
    const path = kind === 'document' ? 'doc' : 'room';
    const url = `${window.location.origin}/${path}/${id}`;
    try {
      await navigator.clipboard.writeText(url);
      message.success('Link copied. It opens only for people listed here.');
    } catch {
      // The clipboard is unavailable without permission or outside HTTPS.
      setError(`Could not copy. The link is ${url}`);
    }
  };

  return (
    <Modal
      title={kind === 'document' ? 'Share document' : 'Share room'}
      open={open}
      onCancel={onClose}
      destroyOnHidden
      footer={<Button icon={<LinkOutlined />} onClick={copyLink}>Copy link</Button>}
    >
      {error && <Alert type="error" message={error} showIcon style={{ marginBottom: 12 }} />}
      {isOwner && (
        <Form form={form} layout="vertical" onFinish={invite} requiredMark={false}>
          <Form.Item
            name="email"
            label="Invite by email"
            extra="The person needs an account on this editor."
            rules={[{
              required: true,
              type: 'email',
              transform: (value: string | undefined) => value?.trim(),
              message: 'Enter an email address.',
            }]}
          >
            <Input.Search
              type="email"
              enterButton="Invite"
              maxLength={254}
              loading={inviting}
              onSearch={() => form.submit()}
            />
          </Form.Item>
        </Form>
      )}
      <List
        loading={loading}
        dataSource={members}
        rowKey={(member) => member.user_id}
        renderItem={(member) => (
          <List.Item
            actions={isOwner && member.role === 'member' ? [
              <Popconfirm
                key="remove"
                title={`Remove ${member.email}?`}
                okText="Remove"
                onConfirm={() => remove(member)}
              >
                <Button type="link" danger aria-label={`Remove ${member.email}`}>Remove</Button>
              </Popconfirm>,
            ] : []}
          >
            <span>
              {member.email}
              {member.user_id === account.id && ' (you)'}
              {member.role === 'owner' && <Tag style={{ marginLeft: 8 }}>Owner</Tag>}
            </span>
          </List.Item>
        )}
      />
    </Modal>
  );
}
