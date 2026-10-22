import type {
  ActivityDay,
  AlgorithmMode,
  SavedProfile,
  Liveness,
  LoginRequested,
  Readiness,
  Snapshot,
  SwitchKey,
  SwitchView,
  TelegramEnrolment,
  TradeDay,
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
  addHoliday: (day: string) =>
    request<{ saved: boolean }>("/api/calendar/holidays", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ day }),
    }),
  addSession: (day: string, opensMinute: number, closesMinute: number) =>
    request<{ saved: boolean }>("/api/calendar/sessions", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ day, opens_minute: opensMinute, closes_minute: closesMinute }),
    }),
  removeCalendarDay: (day: string) =>
    request<{ saved: boolean }>(`/api/calendar/${encodeURIComponent(day)}`, { method: "DELETE" }),
  requestHelperLogin: () =>
    request<LoginRequested>("/api/dhan/helper/login", { method: "POST" }),
  requestCachedLogin: () =>
    request<LoginRequested>("/api/dhan/login/cached", { method: "POST" }),
  setAlgorithmOn: (key: string, value: boolean) =>
    request<{ applied: boolean }>(`/api/algorithms/${encodeURIComponent(key)}/on`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ value }),
    }),
  setAlgorithmMode: (key: string, mode: AlgorithmMode) =>
    request<{ applied: boolean }>(`/api/algorithms/${encodeURIComponent(key)}/mode`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ mode }),
    }),
  setSwitch: (key: SwitchKey, value: boolean) =>
    request<{ applied: boolean; switch: SwitchView }>(`/api/control/${key}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ value }),
    }),
  enrolTelegram: () =>
    request<{ enrolled: boolean; enrolment: TelegramEnrolment }>("/api/telegram/enrol", {
      method: "POST",
    }),
  resetTelegram: () =>
    request<{ enrolled: boolean; enrolment: TelegramEnrolment }>(
      "/api/telegram/enrol/reset",
      { method: "POST" },
    ),
  profile: (name: string) =>
    request<{ name: string; profile: SavedProfile }>(
      `/api/profiles/${encodeURIComponent(name)}`,
    ),
  saveProfile: (name: string, profile: SavedProfile) =>
    request<{ saved: boolean; revision: number }>(
      `/api/profiles/${encodeURIComponent(name)}`,
      {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(profile),
      },
    ),
  applyProfile: (
    name: string,
    revision: number,
    expectedActiveRevision: number | null,
  ) =>
    request<{ applied: boolean; revision: number }>(
      `/api/profiles/${encodeURIComponent(name)}/apply`,
      {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          revision,
          expected_active_revision: expectedActiveRevision,
        }),
      },
    ),
  requestUnwind: (intent: string) =>
    request<{ requested: boolean; intent: string }>(
      `/api/execution/${encodeURIComponent(intent)}/unwind`,
      { method: "POST" },
    ),
  exit: (intent: string) =>
    request<{ requested: boolean; intent: string }>(
      `/api/execution/${encodeURIComponent(intent)}/exit`,
      { method: "POST" },
    ),
  trades: (day?: string) =>
    request<TradeDay>(day === undefined ? "/api/trades" : `/api/trades?day=${day}`),
  activity: (day?: string) =>
    request<ActivityDay>(day === undefined ? "/api/activity" : `/api/activity?day=${day}`),
};
