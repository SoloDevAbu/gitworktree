import {
  defaults,
  fontSizes,
  styles,
  type ThemeId,
  type AppearancePreferences,
} from "./model";
import { Icon } from "@/components/ui/Icon";

export function Appearance({
  value,
  saving,
  apply,
  issue,
}: {
  value: AppearancePreferences;
  saving: boolean;
  apply: (next: AppearancePreferences) => void;
  issue: string;
}) {
  const { theme, backgrounds } = value;
  function change(art: (typeof backgrounds)[ThemeId]) {
    apply({ ...value, backgrounds: { ...backgrounds, [theme]: art } });
  }
  return (
    <fieldset disabled={saving} className="appearance">
      <legend>Appearance</legend>
      <p>Choose how Worktree looks. Each style remembers its own artwork.</p>
      <div className="choices">
        {(Object.keys(styles) as ThemeId[]).map((id) => (
          <button
            key={id}
            aria-pressed={id === theme}
            onClick={() => apply({ ...value, theme: id })}
          >
            <span
              className="mini"
              data-theme={id}
              data-main={backgrounds[id].main}
              data-sidebar={backgrounds[id].sidebar}
              aria-hidden="true"
            >
              <i />
              <span>
                <b />
                <b />
                <b />
                <b />
                <b />
                <b />
                <b />
                <b />
                <b />
              </span>
            </span>
            <span>
              {styles[id].name}
              {id === theme && <Icon name="check" />}
            </span>
          </button>
        ))}
      </div>
      <div className="tools">
        <label>
          Font size
          <select
            value={value.fontSize}
            onChange={(e) => {
              const fontSize = fontSizes[e.target.selectedIndex];
              if (fontSize) apply({ ...value, fontSize });
            }}
          >
            {fontSizes.map((size) => (
              <option key={size}>{size}</option>
            ))}
          </select>
        </label>
        {(["main", "sidebar"] as const).map((slot) => (
          <label key={slot}>
            {slot === "main" ? "Main artwork" : "Sidebar artwork"}
            <select
              value={backgrounds[theme][slot]}
              onChange={(e) =>
                change({ ...backgrounds[theme], [slot]: e.target.value })
              }
            >
              {Object.entries(styles[theme][slot]).map(([id, title]) => (
                <option key={id} value={id}>
                  {title}
                </option>
              ))}
              <option value="off">Off</option>
            </select>
          </label>
        ))}
        <button onClick={() => change(defaults.backgrounds[theme])}>
          Restore theme defaults
        </button>
      </div>
      {issue && <p role="alert">{issue}</p>}
    </fieldset>
  );
}
