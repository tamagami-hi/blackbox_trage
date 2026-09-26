import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../../src/api/client";
import { isDirty, resetProfileStore, same, useProfile } from "../../../src/box_arbitrage/stores/profile";
import type { SavedProfile } from "../../../src/types/api";

const SAVED: SavedProfile = {
  watcher: { heartbeat_ms: 50, entry_gate_paise: 120_000 },
  some_future_group: { kept: true },
} as never;

async function loaded() {
  vi.spyOn(api, "profile").mockResolvedValue({ name: "default", profile: SAVED });
  await useProfile.getState().load("default");
}

describe("the profile draft", () => {
  beforeEach(() => {
    resetProfileStore();
    vi.restoreAllMocks();
  });

  it("compares by structure rather than by key order", () => {
    expect(same({ a: 1, b: 2 }, { b: 2, a: 1 })).toBe(true);
    expect(same({ a: 1 }, { a: 1, b: undefined })).toBe(true);
    expect(same({ a: 1 }, { a: 2 })).toBe(false);
    expect(same([1, 2], [1, 2])).toBe(true);
    expect(same([1, 2], [2, 1])).toBe(false);
  });

  it("is clean the moment it is loaded", async () => {
    await loaded();
    expect(isDirty(useProfile.getState())).toBe(false);
  });

  it("editing the draft never reaches into the saved baseline", async () => {
    await loaded();
    useProfile.getState().edit((held) => ({
      ...held,
      watcher: { ...(held.watcher as object), heartbeat_ms: 25 } as never,
    }));

    expect(isDirty(useProfile.getState())).toBe(true);
    const saved = useProfile.getState().saved as { watcher: { heartbeat_ms: number } };
    expect(saved.watcher.heartbeat_ms).toBe(50);
  });

  it("reset restores the saved revision and drops the dirty flag", async () => {
    await loaded();
    useProfile.getState().edit((held) => ({ ...held, watcher: { heartbeat_ms: 9 } as never }));
    useProfile.getState().reset();

    expect(isDirty(useProfile.getState())).toBe(false);
    const draft = useProfile.getState().draft as { watcher: { heartbeat_ms: number } };
    expect(draft.watcher.heartbeat_ms).toBe(50);
  });

  it("saving sends the whole profile, including groups it does not understand", async () => {
    await loaded();
    const saved = vi
      .spyOn(api, "saveProfile")
      .mockResolvedValue({ saved: true, revision: 12 });

    useProfile.getState().edit((held) => ({ ...held, watcher: { heartbeat_ms: 25 } as never }));
    const revision = await useProfile.getState().save();

    expect(revision).toBe(12);
    const body = saved.mock.calls[0]?.[1];
    expect(body?.some_future_group).toEqual({ kept: true });
    expect(isDirty(useProfile.getState())).toBe(false);
  });

  it("refuses to apply while the draft is dirty", async () => {
    await loaded();
    const applied = vi.spyOn(api, "applyProfile");
    useProfile.getState().edit((held) => ({ ...held, watcher: { heartbeat_ms: 25 } as never }));

    const ok = await useProfile.getState().apply(1, null);

    expect(ok).toBe(false);
    expect(applied).not.toHaveBeenCalled();
    expect(useProfile.getState().problem).toMatch(/unsaved edits/);
  });

  it("an edit withdraws a revision that was offered for apply", async () => {
    await loaded();
    vi.spyOn(api, "saveProfile").mockResolvedValue({ saved: true, revision: 12 });
    useProfile.getState().edit((held) => ({ ...held, watcher: { heartbeat_ms: 25 } as never }));
    await useProfile.getState().save();
    expect(useProfile.getState().pendingRevision).toBe(12);

    useProfile.getState().edit((held) => ({ ...held, watcher: { heartbeat_ms: 30 } as never }));

    expect(useProfile.getState().pendingRevision).toBeNull();
  });

  it("applies a clean draft against the expected active revision", async () => {
    await loaded();
    const applied = vi
      .spyOn(api, "applyProfile")
      .mockResolvedValue({ applied: true, revision: 12 });

    const ok = await useProfile.getState().apply(12, 11);

    expect(ok).toBe(true);
    expect(applied).toHaveBeenCalledWith("default", 12, 11);
  });

  it("surfaces a refused apply instead of reporting success", async () => {
    await loaded();
    vi.spyOn(api, "applyProfile").mockRejectedValue(new Error("revision conflict"));

    const ok = await useProfile.getState().apply(12, 11);

    expect(ok).toBe(false);
    expect(useProfile.getState().problem).toMatch(/revision conflict/);
  });

  it("surfaces a failed load rather than leaving an empty draft to edit", async () => {
    vi.spyOn(api, "profile").mockRejectedValue(new Error("no saved revision"));

    await useProfile.getState().load("missing");

    expect(useProfile.getState().draft).toBeNull();
    expect(useProfile.getState().problem).toMatch(/no saved revision/);
  });
});
