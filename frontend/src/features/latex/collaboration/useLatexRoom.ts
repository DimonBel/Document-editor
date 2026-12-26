import { useState } from 'react';
import { message } from 'antd';
import { nanoid } from 'nanoid';
import { useLatexStore } from '../../../store/latexStore';
import { roomsApi } from '../../../core/api/roomsApi';
import type { RoomInfo } from '../../../types';

/** Joining, creating, leaving and committing rooms. */
export function useLatexRoom() {
  const [showRoomModal, setShowRoomModal] = useState(false);
  const [showCommitModal, setShowCommitModal] = useState(false);
  const [roomName, setRoomName] = useState('');
  const [rooms, setRooms] = useState<RoomInfo[]>([]);
  const [loadingRooms, setLoadingRooms] = useState(false);
  const { roomId, roomName: currentRoomName, joinLatexRoom, leaveLatexRoom } = useLatexStore();

  const fetchRooms = async () => {
    setLoadingRooms(true);
    try {
      setRooms(await roomsApi.list());
    } catch {
      message.error('Failed to load rooms');
    } finally {
      setLoadingRooms(false);
    }
  };

  const handleJoinRoom = (room: RoomInfo) => {
    joinLatexRoom(room.id, room.name);
    setShowRoomModal(false);
    message.success(`Joined room: ${room.name}`);
  };

  const handleCreateRoom = async () => {
    if (!roomName.trim()) {
      message.warning('Enter a room name');
      return;
    }
    try {
      const room = await roomsApi.create(roomName.trim());
      joinLatexRoom(room.id, room.name);
      setRoomName('');
      setShowRoomModal(false);
      message.success(`Created and joined: ${room.name}`);
    } catch {
      message.error('Failed to create room');
    }
  };

  const handleLeaveRoom = () => {
    leaveLatexRoom();
    message.info('Left the room');
  };

  /** Saves `source` as a named point in the room's history. */
  const handleCommit = async (source: string) => {
    if (!roomId) return;
    try {
      await roomsApi.commit(roomId, {
        id: nanoid(), timestamp: Date.now(), latexContent: source, annotationCount: 0,
      });
      message.success('Committed');
      setShowCommitModal(false);
    } catch {
      message.error('Failed to save commit');
    }
  };

  return { roomId, currentRoomName, leaveLatexRoom, showRoomModal, setShowRoomModal,
    showCommitModal, setShowCommitModal, roomName, setRoomName, rooms, loadingRooms, fetchRooms,
    handleJoinRoom, handleCreateRoom, handleLeaveRoom, handleCommit };
}
