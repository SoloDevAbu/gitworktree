import { createContext, useEffect, useState } from "react";
import { call } from "@/features/workspaces";

export const styles = {
  "midnight-dunes": {
    name: "Midnight Dunes",
    main: {
      night: "Moonlit desert",
      aurora: "Aurora fjord",
      canyon: "Ember canyon",
      cosmos: "Violet orbit",
    },
    sidebar: { dunes: "Layered dunes" },
  },
  "japan-pixel": {
    name: "Japan Pixel",
    main: {
      sunset: "Mountain sunset",
      fuji: "Mount Fuji",
      sakura: "Cherry blossoms",
      torii: "Lakeside torii",
    },
    sidebar: { pagoda: "Autumn pagoda" },
  },
};
export type ThemeId = keyof typeof styles;
export const Theme = createContext<ThemeId>("midnight-dunes");
export const fontSizes = ["Small", "Normal", "Large", "Extra large"] as const;
export interface AppearancePreferences {
  fontSize: (typeof fontSizes)[number];
  theme: ThemeId;
  backgrounds: Record<ThemeId, { main: string; sidebar: string }>;
}
export const defaults: AppearancePreferences = {
  fontSize: "Normal",
  theme: "midnight-dunes",
  backgrounds: {
    "midnight-dunes": { main: "off", sidebar: "off" },
    "japan-pixel": { main: "sunset", sidebar: "pagoda" },
  },
};
export function useAppearance() {
  const [saved, setSaved] = useState<AppearancePreferences>();
  const [saving, setSaving] = useState(false);
  const [issue, setIssue] = useState("");
  useEffect(() => {
    let live = true;
    call<AppearancePreferences>({ op: "getAppearance" })
      .then((value) => {
        if (live) setSaved(value);
      })
      .catch(() => {
        if (live) {
          setIssue("Could not read appearance. Using Midnight Dunes.");
          setSaved(defaults);
        }
      });
    return () => {
      live = false;
    };
  }, []);
  async function apply(next: AppearancePreferences) {
    if (!saved || saving) return;
    setIssue("");
    setSaving(true);
    setSaved(next);
    try {
      await call({ op: "setAppearance", appearance: next });
    } catch {
      setSaved(saved);
      setIssue(
        "Could not save appearance. Check configuration folder permissions and try again.",
      );
    } finally {
      setSaving(false);
    }
  }
  return { saved, saving, issue, apply };
}
