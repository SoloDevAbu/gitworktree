use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Theme {
    #[default]
    MidnightDunes,
    JapanPixel,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Art {
    main: String,
    sidebar: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Backgrounds {
    midnight_dunes: Art,
    japan_pixel: Art,
}

impl Default for Backgrounds {
    fn default() -> Self {
        Self {
            midnight_dunes: Art {
                main: "off".into(),
                sidebar: "off".into(),
            },
            japan_pixel: Art {
                main: "sunset".into(),
                sidebar: "pagoda".into(),
            },
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
enum FontSize {
    Small,
    #[default]
    Normal,
    Large,
    #[serde(rename = "Extra large")]
    ExtraLarge,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    #[serde(default, rename = "fontSize")]
    font_size: FontSize,
    theme: Theme,
    backgrounds: Backgrounds,
}

impl Appearance {
    fn valid(&self) -> bool {
        let dark = &self.backgrounds.midnight_dunes;
        let japan = &self.backgrounds.japan_pixel;
        matches!(
            dark.main.as_str(),
            "off" | "night" | "aurora" | "canyon" | "cosmos"
        ) && matches!(dark.sidebar.as_str(), "off" | "dunes")
            && matches!(
                japan.main.as_str(),
                "off" | "sunset" | "fuji" | "sakura" | "torii"
            )
            && matches!(japan.sidebar.as_str(), "off" | "pagoda")
    }
}

// Tolerate a missing or retired style on disk without losing trusted locations.
// IPC writes, in contrast, must match the exact catalog.
pub(super) fn read_saved<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Appearance, D::Error> {
    let raw = Value::deserialize(d)?;
    Ok(serde_json::from_value::<Appearance>(raw)
        .ok()
        .filter(Appearance::valid)
        .unwrap_or_default())
}

impl Workspace {
    pub(super) fn save_appearance(&mut self, path: &Path, next: Appearance) -> R<Value> {
        if !next.valid() {
            return Err("Unknown background. Choose a bundled illustration.");
        }
        let old = std::mem::replace(&mut self.prefs.appearance, next);
        self.save(path).inspect_err(|_| self.prefs.appearance = old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_and_incomplete_prefs_keep_workspace_data() {
        for legacy in ["system", "light", "dark"] {
            let p: Prefs =
                serde_json::from_value(json!({"theme":legacy,"days":60,"roots":["project"]}))
                    .unwrap();
            assert_eq!(p.appearance, Appearance::default());
            assert_eq!(p.days, 60);
            assert_eq!(p.roots, [PathBuf::from("project")]);
        }
        let p: Prefs =
            serde_json::from_value(json!({"appearance":{"theme":"retired"},"days":7})).unwrap();
        assert_eq!(p.appearance, Appearance::default());
        assert_eq!(p.days, 7);
    }

    #[test]
    fn main_artwork_is_specific_to_its_style_and_slot() {
        for (night, day) in [
            ("aurora", "fuji"),
            ("canyon", "sakura"),
            ("cosmos", "torii"),
        ] {
            let mut appearance = Appearance::default();
            appearance.backgrounds.midnight_dunes.main = night.into();
            appearance.backgrounds.japan_pixel.main = day.into();
            let saved: Prefs = serde_json::from_value(json!({"appearance":appearance})).unwrap();
            assert_eq!(saved.appearance, appearance);
            appearance.backgrounds.japan_pixel.sidebar = day.into();
            assert!(!appearance.valid());
            appearance.backgrounds.japan_pixel.sidebar = "off".into();
            appearance.backgrounds.midnight_dunes.main = day.into();
            assert!(!appearance.valid());
        }
    }

    #[test]
    fn preserves_both_styles_and_rejects_invalid_or_failed_writes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("preferences-v1.json");
        let mut w = Workspace::default();
        let mut next = Appearance {
            theme: Theme::JapanPixel,
            font_size: FontSize::Large,
            ..Default::default()
        };
        let mut legacy = json!(next);
        legacy.as_object_mut().unwrap().remove("fontSize");
        let old: Appearance = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(old.font_size, FontSize::Normal);
        assert_eq!(old.theme, Theme::JapanPixel);
        legacy["fontSize"] = json!("huge");
        assert!(serde_json::from_value::<Appearance>(legacy).is_err());
        next.backgrounds.japan_pixel.sidebar = "off".into();
        next.backgrounds.midnight_dunes.main = "off".into();
        w.save_appearance(&path, next.clone()).unwrap();
        let p: Prefs = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(p.appearance, next);
        assert!(w
            .save_appearance(temp.path(), Appearance::default())
            .is_err());
        for bad in ["dunes", "../art", "https://example.org"] {
            let mut invalid = next.clone();
            invalid.backgrounds.japan_pixel.main = bad.into();
            assert!(w.save_appearance(&path, invalid).is_err());
        }
        assert_eq!(w.prefs.appearance, next);
        assert!(serde_json::from_value::<Request>(
            json!({"op":"setAppearance","appearance":{"theme":"custom"}})
        )
        .is_err());
    }
}
