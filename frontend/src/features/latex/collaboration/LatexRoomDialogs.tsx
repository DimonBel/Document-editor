import { useState } from 'react';
import { message, Modal } from 'antd';
import { nanoid } from 'nanoid';
import { CreateRoomForm } from '../../room/CreateRoomForm';
import { RoomList } from '../../room/RoomList';
import { useRoomActions } from '../../room/queries';
import { useDialogFocus } from '../../../shared/components/useDialogFocus';

type JoinProps = {
  open: boolean;
  onClose: () => void;
  onJoin: (roomId: string) => void;
};

export function JoinRoomDialog({ open, onClose, onJoin }: JoinProps) {
  const { create } = useRoomActions();
  const dialog = useDialogFocus();
  return (
    <Modal title="Join or create a room" open={open} onCancel={onClose} footer={null} width={500} destroyOnHidden
      afterOpenChange={dialog.afterOpenChange}>
      <div ref={dialog.content}>
        <CreateRoomForm createRoom={create} onCreated={(room) => onJoin(room.id)} />
        <h2 className="ltx-dialog-heading">Your rooms</h2>
        <RoomList onJoin={(room) => onJoin(room.id)} />
      </div>
    </Modal>
  );
}

type VersionProps = {
  roomId: string;
  roomName: string;
  source: string;
  open: boolean;
  onClose: () => void;
};

/** Saves the current source as a point in the room's history. */
export function SaveVersionDialog({ roomId, roomName, source, open, onClose }: VersionProps) {
  const { commit } = useRoomActions();
  const [saving, setSaving] = useState(false);

  const save = async () => {
    setSaving(true);
    try {
      await commit({
        roomId,
        input: { id: nanoid(), timestamp: Date.now(), latexContent: source, annotationCount: 0 },
      });
      message.success('Version saved');
      onClose();
    } catch (error) {
      message.error(`Could not save the version: ${error instanceof Error ? error.message : 'try again'}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal title="Save version" open={open} onCancel={onClose} onOk={save} okText="Save version"
      confirmLoading={saving}>
      <p>Keeps the current source of <strong>{roomName}</strong> in its history.</p>
      <p>{source.length} characters</p>
    </Modal>
  );
}
