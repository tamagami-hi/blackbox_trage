import { create } from "zustand";
import { api } from "../api/client";
import type { SavedProfile } from "../types/api";

/**
 * The profile draft, and the three states a profile is in at once.
 *
 * A profile is a *draft* being edited here, a *saved* immutable revision on
 * disk, and an *active* revision the engine is evaluating against. They are
 * routinely all different, and every control on the trade page has to say which
 * one it is showing, so the distinction lives in the store rather than in each
 * panel's head.
 *
 * Two rules fall out of that and are enforced here rather than by convention:
 *
 *   - A dirty draft cannot be applied. Apply names an exact saved revision, and
 *     applying while edits are unsaved would activate something the operator is
 *     not looking at.
 *   - Market data never touches the draft. The engine snapshot arrives several
 *     times a second; if it could write into these fields, a half-typed entry
 *     gate would be overwritten mid-keystroke. Nothing in this store subscribes
 *     to the stream.
 */
export interface ProfileStore {
  name: string | null;
  /** The last saved revision, as fetched. The baseline Reset returns to. */
  saved: SavedProfile | null;
  savedRevision: number | null;
  /** What the operator is editing. Never written by the engine stream. */
  draft: SavedProfile | null;
  loading: boolean;
  busy: boolean;
  problem: string | null;
  /** Set after a save so the page can offer to apply that exact revision. */
  pendingRevision: number | null;

  load: (name: string) => Promise<void>;
  edit: (change: (draft: SavedProfile) => SavedProfile) => void;
  reset: () => void;
  save: () => Promise<number | null>;
  apply: (revision: number, expectedActive: number | null) => Promise<boolean>;
  clearProblem: () => void;
}

/**
 * Deep structural comparison over the JSON shapes a profile is made of.
 *
 * `JSON.stringify` would be shorter and would compare key order as well as
 * content, so reordering a group during an edit would read as dirty when
 * nothing changed.
 */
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
        // A fresh object, so editing the draft can never reach into the
        // baseline that Reset restores from.
        draft: structuredClone(profile),
        loading: false,
        pendingRevision: null,
      });
    } catch (cause) {
      set({ loading: false, problem: String(cause) });
    }
  },

  edit: (change) => {
    const { draft } = get();
    if (draft === null) {
      return;
    }
    // A saved revision that is no longer what the operator is looking at must
    // not stay offered for Apply.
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
