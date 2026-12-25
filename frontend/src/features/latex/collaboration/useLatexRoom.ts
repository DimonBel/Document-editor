import { useCallback, useState, type Dispatch, type SetStateAction } from 'react';
import { message } from 'antd';
import { nanoid } from 'nanoid';
import { useLatexStore } from '../../../store/latexStore';
import { useLatexCollab } from '../../collaboration/useLatexCollab';
import { useAccount } from '../../account/accountContext';
import { roomsApi } from '../../../core/api/roomsApi';
import type { RoomInfo } from '../../../types';
import type { LatexStatus } from '../preview/useLatexPreview';

export function useLatexRoom(source: string, setSource: Dispatch<SetStateAction<string>>,
  setStatus: Dispatch<SetStateAction<LatexStatus>>, setHasCompiled: Dispatch<SetStateAction<boolean>>) {
  const { id: accountId } = useAccount();
  const [showRoomModal, setShowRoomModal] = useState(false);
  const [showCommitModal, setShowCommitModal] = useState(false);
  const [roomName, setRoomName] = useState('');
  const [rooms, setRooms] = useState<RoomInfo[]>([]);
  const [loadingRooms, setLoadingRooms] = useState(false);

  const handleSourceChange = useCallback((newSource: string) => {
    setSource(newSource);
    setStatus('idle');
    setHasCompiled(false);
  }, []);

  const { roomId, roomName: currentRoomName, clientName, elements, connected, joinLatexRoom, leaveLatexRoom, clearAnnotations } = useLatexStore();
  const { sendSourceUpdate, remoteUsers } = useLatexCollab(handleSourceChange);

  const handleSourceUpdate = useCallback((newSource: string) => {
    setSource(newSource);
    if (roomId) {
      sendSourceUpdate(newSource);
    }
  }, [sendSourceUpdate, roomId]);

  const remoteUsersList = Object.values(remoteUsers);

  const fetchRooms = async () => {
    setLoadingRooms(true);
    try {
      const list = await roomsApi.list();
      setRooms(list);
    } catch {
      message.error('Failed to load rooms');
    } finally {
      setLoadingRooms(false);
    }
  };

  const handleJoinRoom = async (room: RoomInfo) => {
    let latest: RoomInfo;
    try {
      latest = await roomsApi.get(room.id);
    } catch {
      message.error('Failed to load room');
      return;
    }
    joinLatexRoom(latest.id, latest.name);
    useLatexStore.setState({ commits: latest.commits ?? [] });
    if (latest.latex_source != null) {
      setSource(latest.latex_source);
      setStatus('idle');
      setHasCompiled(false);
    }
    setShowRoomModal(false);
    message.success(`Joined room: ${room.name}`);
  };

  const handleCreateRoom = async () => {
    if (!roomName.trim()) {
      message.warning('Enter a room name');
      return;
    }
    try {
      const room = await roomsApi.create(roomName.trim(), accountId);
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

  const handleCommit = async () => {
    if (!roomId) return;
    const annotationCount = elements.length;
    try {
      const room = await roomsApi.commit(roomId, {
        id: nanoid(), author: clientName, timestamp: Date.now(),
        latexContent: source, annotationCount,
      });
      useLatexStore.setState({ commits: room.commits ?? [] });
      clearAnnotations();
      message.success(`[${clientName}] committed ${annotationCount} annotation${annotationCount !== 1 ? 's' : ''}`);
      setShowCommitModal(false);
    } catch {
      message.error('Failed to save commit');
    }
  };

  return { roomId, currentRoomName, clientName, elements, connected, remoteUsersList,
    showRoomModal, setShowRoomModal, showCommitModal, setShowCommitModal, roomName, setRoomName,
    rooms, loadingRooms, sendSourceUpdate, handleSourceUpdate, fetchRooms, handleJoinRoom,
    handleCreateRoom, handleLeaveRoom, handleCommit };
}
