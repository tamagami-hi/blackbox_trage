import type {
  ActivityDay,
  Liveness,
  LoginRequested,
  Readiness,
  Snapshot,
  SwitchKey,
  SwitchView,
} from "../types/api";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, init);
  if (!response.ok) {
    let detail = `${response.status} ${response.statusText}`;
    try {
      detail = JSON.stringify(await response.json());
    } catch {
      detail = `${response.status} ${response.statusText}`;
    }
    throw new Error(detail);
  }
  return (await response.json()) as T;
}

async function requestAllowingFailure<T>(path: string): Promise<T> {
  const response = await fetch(path);
  return (await response.json()) as T;
}

export const api = {
  state: () => request<Snapshot>("/api/state"),
  health: () => request<Liveness>("/health"),
  ready: () => requestAllowingFailure<Readiness>("/ready"),
  requestLogin: () =>
    request<LoginRequested>("/api/dhan/login", { method: "POST" }),
  requestAutomatedLogin: () =>
    request<LoginRequested>("/api/dhan/login/automated", { method: "POST" }),
  requestCachedLogin: () =>
    request<LoginRequested>("/api/dhan/login/cached", { method: "POST" }),
  setSwitch: (key: SwitchKey, value: boolean) =>
    request<{ applied: boolean; switch: SwitchView }>(`/api/control/${key}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ value }),
    }),
  activity: (day?: string) =>
    request<ActivityDay>(day === undefined ? "/api/activity" : `/api/activity?day=${day}`),
};
