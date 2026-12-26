import { message } from 'antd';

const SESSION_ENDED = 4401;
const ACCESS_REMOVED = 4403;

/**
 * Handles the close codes after which reconnecting is pointless. Returns false
 * for an ordinary disconnect.
 */
export function handleFinalClose(event: CloseEvent, leave: () => void): boolean {
  if (event.code === SESSION_ENDED) {
    window.dispatchEvent(new Event('editor-session-expired'));
    return true;
  }
  if (event.code === ACCESS_REMOVED) {
    message.warning('Your access was removed.');
    leave();
    return true;
  }
  return false;
}
