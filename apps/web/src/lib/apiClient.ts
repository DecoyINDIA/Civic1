import { Civic1ApiClient } from "@civic1/contracts/generated/client";
import type { UserRecord } from "@civic1/contracts/generated/types";

const TOKEN_KEY = "civic1_auth_token_v1";
const USER_KEY = "civic1_auth_user_v1";

export interface StoredAuth {
  token: string | null;
  user: UserRecord | null;
}

export function getApiBaseUrl(): string {
  return process.env.NEXT_PUBLIC_API_URL || "/api";
}

export function loadStoredAuth(): StoredAuth {
  if (typeof window === "undefined") {
    return { token: null, user: null };
  }
  try {
    const token = window.localStorage.getItem(TOKEN_KEY);
    const rawUser = window.localStorage.getItem(USER_KEY);
    const user = rawUser ? (JSON.parse(rawUser) as UserRecord) : null;
    return { token, user };
  } catch {
    return { token: null, user: null };
  }
}

export function saveStoredAuth(token: string, user: UserRecord): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(TOKEN_KEY, token);
  window.localStorage.setItem(USER_KEY, JSON.stringify(user));
  window.dispatchEvent(new Event("civic1-auth-changed"));
}

export function updateStoredUser(user: UserRecord): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(USER_KEY, JSON.stringify(user));
  window.dispatchEvent(new Event("civic1-auth-changed"));
}

export function clearStoredAuth(): void {
  if (typeof window === "undefined") return;
  window.localStorage.removeItem(TOKEN_KEY);
  window.localStorage.removeItem(USER_KEY);
  window.dispatchEvent(new Event("civic1-auth-changed"));
}

export function getApiClient(): Civic1ApiClient {
  const { token } = loadStoredAuth();
  return new Civic1ApiClient(getApiBaseUrl(), token || undefined);
}

export function isOfflineError(err: unknown): boolean {
  if (typeof navigator !== "undefined" && !navigator.onLine) return true;
  if (!(err instanceof Error)) return false;
  const msg = err.message.toLowerCase();
  return (
    msg.includes("failed to fetch") ||
    msg.includes("networkerror") ||
    msg.includes("network error") ||
    msg.includes("load failed") ||
    msg.includes("http 502") ||
    msg.includes("http 503") ||
    msg.includes("http 504") ||
    msg.includes("bad gateway") ||
    msg.includes("econnrefused")
  );
}

export function formatApiError(err: unknown): string {
  if (isOfflineError(err)) {
    return "API unreachable or device is offline. Changes can be saved locally and synced later.";
  }
  if (err instanceof Error) {
    return err.message;
  }
  return "Unexpected error communicating with Civic1 API.";
}
