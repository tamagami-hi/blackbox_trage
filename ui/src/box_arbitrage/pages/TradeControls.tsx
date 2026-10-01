import { useEffect, useState } from "react";
import { Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { RuntimeFlow } from "../flowchart/RuntimeFlow";
import { StageTwoControls } from "../controls/DepthWatch";
import { MarginControls, UniverseControls } from "../controls/SetupControls";
import { StageOneControls } from "../controls/StageOneControls";
import { ExecutionBook } from "../controls/ExecutionBook";
import { OrderControls, TradingDayControls } from "../controls/ExecutionControls";
import { ExitControls } from "../controls/ExitControls";
import { LiveEvaluation } from "../controls/LiveEvaluation";
import { NodeReport } from "../controls/NodeReport";
import { RunSwitches } from "../controls/RunSwitches";
import { TariffControls } from "../controls/TariffControls";
import { useEngine, useSpectator } from "../../stores/engine";
import { isDirty, useProfile } from "../stores/profile";
import { starterProfile, tariffsOf, unset } from "../stores/starter";
import type { RuntimeNode } from "../../types/api";

function EditSwitch() {
  const editing = useProfile((store) => store.editing);
  const setEditing = useProfile((store) => store.setEditing);
  const draft = useProfile((store) => store.draft);
  const spectator = useSpectator();
  return (
    <div className="switch edit-switch">
      <span className="switch-name">
        <span>enable edits</span>
        {draft === null ? (
          <span className="muted">create a profile or pick one first</span>
        ) : null}
      </span>
      <button
        type="button"
        className="toggle"
        data-on={editing}
        disabled={draft === null || spectator}
        aria-label={`enable edits ${editing ? "on" : "off"}`}
        onClick={() => setEditing(!editing)}
      >
        {editing ? "on" : "off"}
      </button>
    </div>
  );
}

function NewProfile() {
  const card = useEngine((store) => store.snapshot?.profiles_view.published_card ?? null);
  const tariffs = card === null ? null : tariffsOf(card);
  const create = useProfile((store) => store.create);
  const dirty = useProfile((store) => isDirty(store));
  const spectator = useSpectator();
  const [name, setName] = useState("");
  return (
    <form
      className="profile-new"
      onSubmit={(event) => {
        event.preventDefault();
        if (!spectator && tariffs !== null && create(name, starterProfile(tariffs))) {
          setName("");
        }
      }}
    >
      <label className="field-label" htmlFor="profile-new-name">
        new profile
      </label>
      <input
        id="profile-new-name"
        value={name}
        maxLength={64}
        placeholder="name"
        disabled={dirty || spectator}
        onChange={(event) => setName(event.target.value)}
      />
      <button
        type="submit"
        disabled={dirty || spectator || tariffs === null || name.trim() === ""}
      >
        create
      </button>
    </form>
  );
}

function ProfileBar() {
  const activeName = useEngine((store) => store.snapshot?.profiles_view?.active_name ?? null);
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );
  const names = useEngine((store) => store.snapshot?.profiles_view?.names);
  const name = useProfile((store) => store.name);
  const saved = useProfile((store) => store.saved);
  const load = useProfile((store) => store.load);
  const dirty = useProfile((store) => isDirty(store));
  const known = names ?? [];
  const unsaved = name !== null && saved === null;

  return (
    <Panel
      title="Profile"
      span={6}
      tone="control"
      aside={
        <>
          <Pill tone={dirty ? "warn" : "neutral"}>{dirty ? "unsaved" : "clean"}</Pill>
          <Pill tone={activeRevision === null ? "off" : "good"}>
            {activeRevision === null ? "none active" : `active r${activeRevision}`}
          </Pill>
        </>
      }
    >
      <div className="profile-bar">
        <div className="profile-pick">
          <label className="field-label" htmlFor="profile-name">
            profile
          </label>
          <select
            id="profile-name"
            value={name ?? ""}
            disabled={dirty || known.length === 0}
            onChange={(event) => void load(event.target.value)}
          >
            {name === null || unsaved ? (
              <option value={name ?? ""}>{name ?? "select a profile"}</option>
            ) : null}
            {known.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
                {entry === activeName ? " · active" : ""}
              </option>
            ))}
          </select>
        </div>
        <NewProfile />
        <EditSwitch />
      </div>
    </Panel>
  );
}

function Actions() {
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );
  const draft = useProfile((store) => store.draft);
  const saved = useProfile((store) => store.saved);
  const busy = useProfile((store) => store.busy);
  const problem = useProfile((store) => store.problem);
  const saveAndApply = useProfile((store) => store.saveAndApply);
  const reset = useProfile((store) => store.reset);
  const dirty = useProfile((store) => isDirty(store));
  const spectator = useSpectator();
  const missing = unset(draft);

  return (
    <Panel title="Actions" span={12} tone="control">
      <div className="actions">
        <button
          type="button"
          disabled={spectator || busy || draft === null || !dirty || missing.length > 0}
          onClick={() => void saveAndApply(activeRevision)}
        >
          save and apply
        </button>
        <button
          type="button"
          disabled={spectator || busy || !dirty || saved === null}
          onClick={reset}
        >
          reset to saved
        </button>
      </div>
      <p className="muted">
        {missing.length > 0
          ? `Set ${missing.join(", ")} before saving.`
          : dirty
            ? "Saving writes a new revision and puts it in force at the next evaluation; trading keeps running."
            : "Nothing to save."}
      </p>
      {problem === null ? null : <p className="error">{problem}</p>}
    </Panel>
  );
}

function Controls() {
  const spectator = useSpectator();
  const activeName = useEngine((store) => store.snapshot?.profiles_view?.active_name ?? null);
  const loading = useProfile((store) => store.loading);
  const draft = useProfile((store) => store.draft);
  const editing = useProfile((store) => store.editing);

  if (draft === null) {
    return (
      <Panel title="Controls" span={6} tone="control">
        <p className="muted">
          {loading
            ? "reading the saved profile"
            : activeName === null
              ? "no profile is saved yet; name one under new profile to start"
              : "waiting for the engine"}
        </p>
      </Panel>
    );
  }

  return (
    <>
      <div className="trade-scroll">
        <fieldset
          className="trade-controls"
          disabled={!editing || spectator}
          data-locked={!editing || spectator}
        >
          <legend className="visually-hidden">profile controls</legend>
          <UniverseControls />
          <MarginControls />
          <StageOneControls />
          <StageTwoControls />
          <OrderControls />
          <ExitControls />
          <TradingDayControls />
          <TariffControls />
        </fieldset>
      </div>
      <Actions />
    </>
  );
}

export function TradeControls() {
  const lastUsed = useEngine((store) => store.snapshot?.profiles_view?.last_used ?? null);
  const name = useProfile((store) => store.name);
  const load = useProfile((store) => store.load);
  const [selected, setSelected] = useState<RuntimeNode | null>(null);

  useEffect(() => {
    if (name === null && lastUsed !== null) {
      void load(lastUsed);
    }
  }, [lastUsed, load, name]);

  return (
    <div className="grid">
      <div className="trade-top">
        <ProfileBar />
        <RunSwitches />
      </div>
      <div className="trade-columns">
        <div className="trade-column trade-column-scroll">
          <div className="trade-scroll-frame">
            <Controls />
          </div>
        </div>
        <div className="trade-column">
          <RuntimeFlow selected={selected} onSelect={setSelected} />
          <NodeReport selected={selected} onSelect={setSelected} />
        </div>
      </div>
      <div className="trade-wide">
        <LiveEvaluation />
        <ExecutionBook />
      </div>
    </div>
  );
}
