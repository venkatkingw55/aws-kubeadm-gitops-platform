import type { AuthResponse } from "./types";

const base = import.meta.env.VITE_API_GATEWAY_URL ?? "http://127.0.0.1:8080";

const ACCESS = "shop.access";
const REFRESH = "shop.refresh";
const SESSION = "shop.session";
const EMAIL = "shop.email";

export function sessionId(): string {
  let id = localStorage.getItem(SESSION);
  if (!id) {
    id = crypto.randomUUID();
    localStorage.setItem(SESSION, id);
  }
  return id;
}

export function accessToken(): string | null {
  return localStorage.getItem(ACCESS);
}

export function currentEmail(): string | null {
  return localStorage.getItem(EMAIL);
}

export function saveSession(auth: AuthResponse) {
  localStorage.setItem(ACCESS, auth.access_token);
  localStorage.setItem(REFRESH, auth.refresh_token);
  localStorage.setItem(EMAIL, auth.user.email);
  window.dispatchEvent(new Event("shop-auth"));
}

export function clearSession() {
  localStorage.removeItem(ACCESS);
  localStorage.removeItem(REFRESH);
  localStorage.removeItem(EMAIL);
  window.dispatchEvent(new Event("shop-auth"));
}

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function refresh(): Promise<boolean> {
  const token = localStorage.getItem(REFRESH);
  if (!token) return false;
  const response = await fetch(`${base}/api/auth/refresh`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Session-Id": sessionId() },
    body: JSON.stringify({ refresh_token: token }),
  });
  if (!response.ok) {
    clearSession();
    return false;
  }
  saveSession((await response.json()) as AuthResponse);
  return true;
}

export async function api<T>(path: string, init: RequestInit = {}, retry = true): Promise<T> {
  const headers = new Headers(init.headers);
  headers.set("X-Session-Id", sessionId());
  const token = accessToken();
  if (token) headers.set("Authorization", `Bearer ${token}`);
  if (init.body && !headers.has("Content-Type")) headers.set("Content-Type", "application/json");
  const response = await fetch(`${base}${path}`, { ...init, headers });
  if (response.status === 401 && retry && token && !path.startsWith("/api/auth/login")) {
    const ok = await refresh();
    if (ok) return api<T>(path, init, false);
  }
  if (!response.ok) {
    let message = response.statusText;
    try {
      const body = (await response.json()) as { error?: { message?: string } };
      if (body.error?.message) message = body.error.message;
    } catch {
      /* non-json error */
    }
    throw new ApiError(response.status, message);
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

export function money(cents: number): string {
  return new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }).format(cents / 100);
}
