import { useState } from 'react';
import { Button, Drawer, List, message, Modal, Spin, Typography } from 'antd';
import { useRoom } from '../../room/queries';
import type { CommitEntry } from '../../../types';

type Props = {
  roomId: string;
  open: boolean;
  onClose: () => void;
  /** Missing until the room's source has arrived. */
  onRestore?: (source: string) => void;
};

const when = (commit: CommitEntry) => new Date(commit.timestamp).toLocaleString();

/** The saved versions of a room's source, newest first. */
export function VersionHistory({ roomId, open, onClose, onRestore }: Props) {
  const { data: room, isPending, error } = useRoom(open ? roomId : undefined);
  const [shown, setShown] = useState<CommitEntry | null>(null);
  const [modal, modalHolder] = Modal.useModal();
  const versions = [...(room?.commits ?? [])].reverse();

  const copy = async (source: string) => {
    try {
      await navigator.clipboard.writeText(source);
      message.success('Copied');
    } catch {
      message.error('Could not copy. Select the text and copy it yourself.');
    }
  };

  const restore = (commit: CommitEntry) => {
    modal.confirm({
      title: `Restore the version from ${when(commit)}?`,
      content: 'It replaces the source for everyone in the room. You can undo it with Ctrl+Z.',
      okText: 'Restore',
      onOk: () => {
        onRestore?.(commit.latexContent);
        setShown(null);
        onClose();
      },
    });
  };

  return (
    <Drawer title="Version history" placement="right" width={360} open={open} onClose={onClose}>
      {isPending && open ? (
        <Spin aria-label="Loading history" />
      ) : error ? (
        <Typography.Text type="danger" role="alert">{error.message}</Typography.Text>
      ) : (
        <List
          dataSource={versions}
          rowKey={(commit) => commit.id}
          locale={{ emptyText: 'No versions yet. Use “Save version” to keep one.' }}
          renderItem={(commit) => (
            <List.Item
              actions={[
                <Button key="view" type="link" onClick={() => setShown(commit)}
                  aria-label={`View the version from ${when(commit)}`}>
                  View
                </Button>,
              ]}
            >
              <List.Item.Meta
                title={when(commit)}
                description={`${commit.author} · ${commit.latexContent.length} characters`}
              />
            </List.Item>
          )}
        />
      )}
      {modalHolder}
      <Modal
        title={shown ? `Version from ${when(shown)}` : ''}
        open={shown !== null}
        width={720}
        onCancel={() => setShown(null)}
        footer={shown && [
          <Button key="copy" onClick={() => void copy(shown.latexContent)}>Copy</Button>,
          <Button key="restore" type="primary" disabled={!onRestore} onClick={() => restore(shown)}>
            Restore
          </Button>,
        ]}
      >
        <pre className="ltx-version-source" tabIndex={0}>{shown?.latexContent}</pre>
      </Modal>
    </Drawer>
  );
}
