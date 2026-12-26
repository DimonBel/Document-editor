import { useRef, useState } from 'react';
import { Button, Dropdown, Input, message, Modal, type InputRef, type MenuProps } from 'antd';
import { DeleteOutlined, EditOutlined, MoreOutlined } from '@ant-design/icons';

type Props = {
  /** What the item is, for the dialog titles. */
  kind: 'document' | 'room';
  name: string;
  onRename: (name: string) => Promise<unknown>;
  /** Missing for people who may not delete the item. */
  onDelete?: () => Promise<unknown>;
};

const reason = (error: unknown) => (error instanceof Error ? error.message : 'Please try again.');

/** The rename and delete actions of a document or room. */
export function ItemMenu({ kind, name, onRename, onDelete }: Props) {
  const [renaming, setRenaming] = useState(false);
  const [value, setValue] = useState(name);
  const [busy, setBusy] = useState(false);
  const [modal, modalHolder] = Modal.useModal();
  const field = useRef<InputRef>(null);

  const submit = async () => {
    const next = value.trim();
    if (!next) return;
    setBusy(true);
    try {
      await onRename(next);
      setRenaming(false);
    } catch (error) {
      message.error(`Could not rename: ${reason(error)}`);
    } finally {
      setBusy(false);
    }
  };

  const confirmDelete = () => {
    modal.confirm({
      title: `Delete “${name}”?`,
      content: `The ${kind} disappears for everyone it is shared with. This cannot be undone.`,
      okText: 'Delete',
      okButtonProps: { danger: true },
      onOk: async () => {
        try {
          await onDelete?.();
        } catch (error) {
          message.error(`Could not delete: ${reason(error)}`);
        }
      },
    });
  };

  const items: MenuProps['items'] = [
    {
      key: 'rename',
      icon: <EditOutlined />,
      label: 'Rename',
      onClick: () => {
        setValue(name);
        setRenaming(true);
      },
    },
    ...(onDelete ? [{ key: 'delete', icon: <DeleteOutlined />, label: 'Delete', danger: true, onClick: confirmDelete }] : []),
  ];

  return (
    <>
      <Dropdown menu={{ items }} trigger={['click']}>
        <Button type="text" icon={<MoreOutlined />} aria-label={`Actions for ${name}`} />
      </Dropdown>
      {modalHolder}
      <Modal
        title={`Rename ${kind}`}
        open={renaming}
        okText="Rename"
        confirmLoading={busy}
        okButtonProps={{ disabled: !value.trim() }}
        onOk={submit}
        onCancel={() => setRenaming(false)}
        destroyOnHidden
        // The menu and the dialog both move focus as they open; the field wins once they are done.
        afterOpenChange={(open) => open && field.current?.focus({ cursor: 'all' })}
      >
        <Input
          aria-label={`New ${kind} name`}
          value={value}
          maxLength={200}
          ref={field}
          onChange={(event) => setValue(event.target.value)}
          onPressEnter={submit}
        />
      </Modal>
    </>
  );
}
