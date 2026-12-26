import type { CollabState } from '../../core/collab/useCollabSession';
import '../../styles/status-badge.css';

function describe({ connected, synced, save }: CollabState): { tone: string; label: string } {
  if (save === 'rejected') return { tone: 'failed', label: 'Not saved: too large' };
  if (!synced) return { tone: 'waiting', label: 'Connecting…' };
  if (!connected) {
    return save === 'pending'
      ? { tone: 'warning', label: 'Offline, not saved yet' }
      : { tone: 'warning', label: 'Reconnecting…' };
  }
  return save === 'pending' ? { tone: 'waiting', label: 'Saving…' } : { tone: 'ok', label: 'Saved' };
}

/** Says truthfully whether the work on screen is stored. */
export function StatusBadge({ state }: { state: CollabState }) {
  const { tone, label } = describe(state);
  return (
    <span className={`status-badge status-badge--${tone}`} role="status">
      <span className="status-badge__dot" aria-hidden />
      {label}
    </span>
  );
}
