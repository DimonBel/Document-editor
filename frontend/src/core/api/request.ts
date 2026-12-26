export class ApiError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
    this.name = 'ApiError';
  }
}

export async function requestJson<T>(url: string, init: RequestInit = {}): Promise<T> {
  const response = await fetch(url, {
    headers: { 'Content-Type': 'application/json' },
    ...init,
  });
  if (!response.ok) {
    if (response.status === 401) window.dispatchEvent(new Event('editor-session-expired'));
    if (response.status >= 500) {
      throw new ApiError(response.status, 'The service is temporarily unavailable. Try again in a moment.');
    }
    const problem = await response.json().catch(() => null);
    const message = [problem?.detail, problem?.error, problem?.title]
      .find(value => typeof value === 'string' && value.trim());
    throw new ApiError(response.status, message ?? 'The request could not be completed.');
  }
  if (response.status === 204) return undefined as T;
  return response.json() as Promise<T>;
}
