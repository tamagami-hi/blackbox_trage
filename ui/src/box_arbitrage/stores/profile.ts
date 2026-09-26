import { create } from "zustand";
import { api } from "../../api/client";
import type { SavedProfile } from "../../types/api";
import { unset } from "./starter";

export interface ProfileStore {
  name: string | null;
  saved: SavedProfile | null;
  savedRevision: number | null;
  draft: SavedProfile | null;
  loading: boolean;
  busy: boolean;
  problem: string | null;
  pendingRevision: number | null;
  editing: boolean;

  load: (name: string) => Promise<void>;
  create: (name: string, profile: SavedProfile) => boolean;
  setEditing: (editing: boolean) => void;
  saveAndApply: (expectedActive: number | null) => Promise<boolean>;
  edit: (change: (draft: SavedProfile) => SavedProfile) => void;
  reset: () => void;
  save: () => Promise<number | null>;
  apply: (revision: number, expectedActive: number | null) => Promise<boolean>;
  clearProblem: () => void;
}

export function same(left: unknown, right: unknown): boolean {
  if (left === right) {
    return true;
  }
  if (typeof left !== typeof right || left === null || right === null) {
    return false;
  }
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
      return false;
    }
    return left.every((entry, at) => same(entry, right[at]));
  }
  if (typeof left !== "object") {
    return false;
  }
  const mine = left as Record<string, unknown>;
  const theirs = right as Record<string, unknown>;
  const keys = new Set([...Object.keys(mine), ...Object.keys(theirs)]);
  for (const key of keys) {
    if (!same(mine[key], theirs[key])) {
      return false;
    }
  }
  return true;
}

export function isDirty(store: Pick<ProfileStore, "saved" | "draft">): boolean {
  if (store.draft === null) {
    return false;
  }
  if (store.saved === null) {
    return true;
  }
  return !same(store.saved, store.draft);
}

const initial = {
  name: null,
  saved: null,
  savedRevision: null,
  draft: null,
  loading: false,
  busy: false,
  problem: null,
  pendingRevision: null,
  editing: false,
};

export const useProfile = create<ProfileStore>((set, get) => ({
  ...initial,

  load: async (name: string) => {
    set({ loading: true, problem: null });
    try {
      const { profile } = await api.profile(name);
      set({
        name,
        saved: profile,
        draft: structuredClone(profile),
        loading: false,
        pendingRevision: null,
      });
    } catch (cause) {
      set({ loading: false, problem: String(cause) });
    }
  },

  create: (name, profile) => {
    const trimmed = name.trim();
    if (trimmed === "") {
      set({ problem: "a new profile needs a name" });
      return false;
    }
    set({
      name: trimmed,
      saved: null,
      savedRevision: null,
      draft: structuredClone(profile),
      pendingRevision: null,
      problem: null,
      editing: true,
    });
    return true;
  },

  setEditing: (editing) => set({ editing }),

  saveAndApply: async (expectedActive) => {
    const missing = unset(get().draft);
    if (missing.length > 0) {
      set({ problem: `set ${missing.join(", ")} before saving; zero would trade on nothing` });
      return false;
    }
    const revision = await get().save();
    if (revision === null) {
      return false;
    }
    const applied = await get().apply(revision, expectedActive);
    if (applied) {
      set({ editing: false });
    }
    return applied;
  },

  edit: (change) => {
    const { draft } = get();
    if (draft === null) {
      return;
    }
    set({ draft: change(draft), pendingRevision: null });
  },

  reset: () => {
    const { saved } = get();
    if (saved === null) {
      return;
    }
    set({ draft: structuredClone(saved), problem: null, pendingRevision: null });
  },

  save: async () => {
    const { name, draft } = get();
    if (name === null || draft === null) {
      return null;
    }
    set({ busy: true, problem: null });
    try {
      const { revision } = await api.saveProfile(name, draft);
      set({
        saved: structuredClone(draft),
        savedRevision: revision,
        pendingRevision: revision,
        busy: false,
      });
      return revision;
    } catch (cause) {
      set({ busy: false, problem: String(cause) });
      return null;
    }
  },

  apply: async (revision: number, expectedActive: number | null) => {
    const { name } = get();
    if (name === null || isDirty(get())) {
      set({
        problem:
          "there are unsaved edits, and Apply activates a saved revision rather than what is on screen",
      });
      return false;
    }
    set({ busy: true, problem: null });
    try {
      await api.applyProfile(name, revision, expectedActive);
      set({ busy: false, pendingRevision: null });
      return true;
    } catch (cause) {
      set({ busy: false, problem: String(cause) });
      return false;
    }
  },

  clearProblem: () => set({ problem: null }),
}));

export function resetProfileStore() {
  useProfile.setState({ ...initial });
}
