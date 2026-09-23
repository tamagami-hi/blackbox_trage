import { useEffect } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { EntryControls } from "../panels/controls/EntryControls";
import { ExecutionControls } from "../panels/controls/ExecutionControls";
import { ExitControls } from "../panels/controls/ExitControls";
import { LiveEvaluation } from "../panels/controls/LiveEvaluation";
import { TariffControls } from "../panels/controls/TariffControls";
import { useEngine } from "../stores/engine";
import { isDirty, useProfile } from "../stores/profile";

/**
 * The trade controls page: the profile, editable, with the three states a
 * profile is in at once held apart.
 *
 *   draft   what is on screen, never written by the engine stream
 *   saved   an immutable revision on disk
 *   active  the revision the engine is evaluating against
 *
 * Save persists a revision and activates nothing. Apply activates an exact
 * saved revision and refuses while the draft is dirty, because it would
 * otherwise activate something the operator is not looking at. Neither places
 * an order; live execution is a switch on the master page and stays there.
 */
function Header() {
  const activeName = useEngine(
    (store) => store.snapshot?.profiles_view?.active_name ?? null,
  );
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );
  // Selected without a fallback, then defaulted below. `?? []` inside the
  // selector returns a fresh array on every call, which zustand compares by
  // reference and reads as a change, re-rendering forever.
  const names = useEngine((store) => store.snapshot?.profiles_view?.names);
  const name = useProfile((store) => store.name);
  const savedRevision = useProfile((store) => store.savedRevision);
  const load = useProfile((store) => store.load);
  const dirty = useProfile((store) => isDirty(store));

  return (
    <Panel
      title="Profile"
      span={12}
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
      <div className="profile-head">
        <label className="field-label" htmlFor="profile-name">
          profile
        </label>
        <select
          id="profile-name"
          value={name ?? ""}
          disabled={dirty}
          onChange={(event) => void load(event.target.value)}
        >
          {name === null ? <option value="">select a profile</option> : null}
          {(names ?? []).map((entry) => (
            <option key={entry} value={entry}>
              {entry}
              {entry === activeName ? " · active" : ""}
            </option>
          ))}
        </select>
        <span className="muted">
          {savedRevision === null
            ? "no revision saved this session"
            : `last saved r${savedRevision}`}
        </span>
        {dirty ? (
          <span className="muted">
            switching profiles is blocked while edits are unsaved; save or reset first
          </span>
        ) : null}
      </div>
    </Panel>
  );
}

function Actions() {
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );
  const draft = useProfile((store) => store.draft);
  const busy = useProfile((store) => store.busy);
  const problem = useProfile((store) => store.problem);
  const pending = useProfile((store) => store.pendingRevision);
  const save = useProfile((store) => store.save);
  const apply = useProfile((store) => store.apply);
  const reset = useProfile((store) => store.reset);
  const dirty = useProfile((store) => isDirty(store));

  return (
    <Panel title="Actions" span={12} tone="control">
      <div className="actions">
        <button type="button" disabled={busy || draft === null || !dirty} onClick={() => void save()}>
          save a revision
        </button>
        <button type="button" disabled={busy || !dirty} onClick={reset}>
          reset to saved
        </button>
        <button
          type="button"
          disabled={busy || pending === null || dirty}
          onClick={() => {
            if (pending !== null) {
              void apply(pending, activeRevision);
            }
          }}
        >
          {pending === null ? "apply" : `apply r${pending}`}
        </button>
      </div>
      <p className="muted">
        {dirty
          ? "Apply is held back while edits are unsaved: it activates a saved revision, not what is on screen."
          : pending === null
            ? "Saving persists an immutable revision and activates nothing."
            : `r${pending} is saved and not in force; applying it takes effect at the next evaluation boundary.`}
      </p>
      {problem === null ? null : <p className="error">{problem}</p>}
    </Panel>
  );
}

export function TradeControls() {
  const activeName = useEngine(
    (store) => store.snapshot?.profiles_view?.active_name ?? null,
  );
  const name = useProfile((store) => store.name);
  const loading = useProfile((store) => store.loading);
  const draft = useProfile((store) => store.draft);
  const load = useProfile((store) => store.load);

  // Load the active profile once it is known, and never again: re-reading on
  // every snapshot would overwrite whatever is being typed.
  useEffect(() => {
    if (name === null && activeName !== null) {
      void load(activeName);
    }
  }, [activeName, load, name]);

  return (
    <div className="grid">
      <Header />
      {draft === null ? (
        <Panel title="Controls" span={12} tone="control">
          <p className="muted">
            {loading
              ? "reading the saved profile"
              : activeName === null
                ? "no profile is active, so there is nothing to edit yet"
                : "waiting for the engine"}
          </p>
        </Panel>
      ) : (
        <>
          {/* Controls left, what the active revision is doing right — §13's
              two columns. Each panel is span 6, so the grid collapses to one
              column on a narrow viewport without a second layout. */}
          <EntryControls />
          <LiveEvaluation />
          <ExecutionControls />
          <ExitControls />
          <TariffControls />
          <Actions />
        </>
      )}
    </div>
  );
}
