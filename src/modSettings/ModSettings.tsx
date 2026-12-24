import { useCallback, useEffect, useMemo, useState } from "react";
import type { Pack } from "../api";
import { useFresh } from "../history/HistoryPage";
import { Glyph } from "../icons";
import { TextSetting } from "../settings/controls";
import { Dialog, Icon } from "../ui";
import * as api from "./api";
import { type Found, readable, search, sections, titleOf } from "./find";
import "./modSettings.css";

/** More than this at once makes the window slow. */
const SHOWN = 100;

/** Finds and changes what is in the config folder of a pack. */
export function ModSettings(props: { pack: Pack; onError: (error: unknown) => void }) {
  const { pack, onError } = props;
  const load = useCallback(() => api.modSettings(pack.id), [pack.id]);
  const [read, refresh] = useFresh(load, onError);
  const [page, setPage] = useState(read);
  useEffect(() => setPage(read), [read]);
  const [text, setText] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [writing, setWriting] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  /** Goes up after a problem, so that every control shows what is really saved. */
  const [tries, setTries] = useState(0);
  const found = useMemo(() => search(page?.files ?? [], text), [page, text]);

  function take({ undo, path, ...now }: api.Changed) {
    setPage(
      (old) =>
        old && { undo, files: old.files.map((f) => (f.path === path ? { ...f, ...now } : f)) },
    );
  }

  async function work(job: () => Promise<api.Changed>) {
    setBusy(true);
    try {
      take(await job());
    } catch (error) {
      onError(error);
      await refresh();
      setTries((n) => n + 1);
    } finally {
      setBusy(false);
    }
  }

  if (!page) return <p className="none">Looking for settings…</p>;
  if (!page.files.length) {
    return (
      <div className="empty">
        <h2>No mod settings yet</h2>
        <p>Most mods make their settings when the game starts. Play this pack once, then look here.</p>
      </div>
    );
  }

  const change = (file: api.SettingsFile, setting: api.ModSetting, to: api.Value) =>
    void work(() => api.changeSetting(pack.id, file.path, setting, to));
  const undone = page.undo && page.files.find((f) => f.path === page.undo?.path);
  const undoText =
    page.undo &&
    `Undo the change to ${page.undo.name ? readable(page.undo.name.at(-1)!) : "the text"} in ${
      undone ? titleOf(undone) : page.undo.path
    }`;
  let room = SHOWN;

  return (
    <div className="mod-settings">
      <div className="search-row">
        <div className="search">
          <Glyph name="search" />
          <input
            type="search"
            aria-label="Search in mod settings"
            placeholder="Search for a mod or a setting"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </div>
        <button
          disabled={!page.undo || busy}
          title={undoText ?? undefined}
          onClick={() => void work(() => api.undoSettings(pack.id))}
        >
          <Glyph name="undo" />
          Undo
        </button>
      </div>
      <p className="mod-settings-help">
        Changes are saved right away, and count from the next time you start the game.
      </p>
      {!found.length && <p className="none">No mod setting matches “{text.trim()}”.</p>}
      <ul className="settings-files" key={tries}>
        {found.map(({ file, settings }: Found) => {
          const isOpen = open === file.path;
          const all = isOpen ? file.settings : settings.slice(0, Math.max(room, 0));
          if (!isOpen) room -= all.length;
          return (
            <li key={file.path}>
              <div className="settings-file">
                <Icon url={file.icon_url} title={titleOf(file)} />
                <div className="what">
                  <strong>{titleOf(file)}</strong>
                  <span>{file.path}</span>
                </div>
                <button
                  className="quiet"
                  aria-label={`Edit ${file.path} as text`}
                  onClick={() => setWriting(file.path)}
                >
                  Edit as text
                </button>
                {file.settings.length > 0 && (
                  <button
                    aria-expanded={isOpen}
                    aria-label={`${isOpen ? "Hide" : "Show"} the settings in ${file.path}`}
                    onClick={() => setOpen(isOpen ? null : file.path)}
                  >
                    {isOpen
                      ? "Hide"
                      : file.settings.length === 1
                        ? "1 setting"
                        : `${file.settings.length} settings`}
                  </button>
                )}
              </div>
              {sections(all).map(([title, list]) => (
                <section key={title} aria-label={title || titleOf(file)}>
                  {title && <h3>{title}</h3>}
                  {list.map((setting) => (
                    <Row
                      key={setting.name.join("\n")}
                      setting={setting}
                      disabled={busy}
                      onChange={(to) => change(file, setting, to)}
                    />
                  ))}
                </section>
              ))}
              {isOpen && file.more && (
                <p className="settings-more">
                  There is more in this file, such as lists. Use Edit as text for that.
                </p>
              )}
            </li>
          );
        })}
      </ul>
      {room <= 0 && <p className="none">There are more. Add a word to find the right one.</p>}
      {writing && (
        <EditText
          pack={pack}
          path={writing}
          onSaved={take}
          onClose={() => setWriting(null)}
        />
      )}
    </div>
  );
}

function Row(props: {
  setting: api.ModSetting;
  disabled: boolean;
  onChange: (to: api.Value) => void;
}) {
  const { setting, disabled, onChange } = props;
  const label = readable(setting.name.at(-1)!);
  const { min, max } = setting;
  const range =
    min !== null && max !== null
      ? `${min} to ${max}`
      : min !== null
        ? `${min} or more`
        : max !== null
          ? `${max} or less`
          : "";
  const hints = [range, setting.default !== null && `Normally ${setting.default}`];
  return (
    <div className="mod-setting">
      <div className="mod-setting-text">
        <strong title={setting.name.join(" › ")}>{label}</strong>
        {setting.about && <p>{setting.about}</p>}
        {hints.some(Boolean) && <p>{hints.filter(Boolean).join(" · ")}</p>}
      </div>
      {setting.kind === "switch" ? (
        <input
          type="checkbox"
          role="switch"
          aria-label={label}
          checked={setting.value}
          disabled={disabled}
          onChange={(e) => onChange({ kind: "switch", value: e.target.checked })}
        />
      ) : setting.options.length ? (
        <select
          aria-label={label}
          value={setting.options.find((o) => o.toLowerCase() === setting.value.toLowerCase())}
          disabled={disabled}
          onChange={(e) => onChange({ kind: "text", value: e.target.value })}
        >
          {setting.options.map((option) => (
            <option key={option}>{option}</option>
          ))}
        </select>
      ) : (
        <TextSetting
          label={label}
          value={setting.value}
          placeholder="Empty"
          number={setting.kind === "number"}
          onChange={(value) => onChange({ kind: setting.kind, value } as api.Value)}
        />
      )}
    </div>
  );
}

function EditText(props: {
  pack: Pack;
  path: string;
  onSaved: (changed: api.Changed) => void;
  onClose: () => void;
}) {
  const { pack, path } = props;
  const [before, setBefore] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.settingsText(pack.id, path).then(
      (found) => {
        // What a text box makes of it.
        const now = found.replaceAll("\r\n", "\n");
        setBefore(now);
        setText(now);
      },
      (e) => setError(String(e)),
    );
  }, [pack.id, path]);

  async function save() {
    if (before === null) return;
    setBusy(true);
    setError("");
    try {
      props.onSaved(await api.saveText(pack.id, path, before, text));
      props.onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <div className="wide-dialog">
      {/* Escape doesn't throw away what was typed. */}
      <Dialog title={path} onClose={() => (text === (before ?? "") ? props.onClose() : undefined)}>
        <textarea
          className="settings-text"
          aria-label="Text of the file"
          spellCheck={false}
          disabled={before === null}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="buttons">
          <button onClick={props.onClose}>Cancel</button>
          <button
            className="primary"
            disabled={busy || before === null || text === before}
            onClick={() => void save()}
          >
            Save
          </button>
        </div>
      </Dialog>
    </div>
  );
}
