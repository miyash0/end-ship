use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// 表示に使う言語の設定。`Auto` は実行環境の言語に従う
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    Auto,
    Ja,
    En,
}

/// 実際に表示する言語（`Auto` を解決したもの）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ja,
    En,
}

impl Locale {
    pub const ALL: [Locale; 3] = [Locale::Auto, Locale::Ja, Locale::En];

    pub fn as_str(self) -> &'static str {
        match self {
            Locale::Auto => "auto",
            Locale::Ja => "ja",
            Locale::En => "en",
        }
    }

    /// `Auto` なら `detected`（実行環境の言語タグ。例: `ja_JP.UTF-8`、`en-US`）で決める
    pub fn resolve(self, detected: Option<&str>) -> Language {
        match self {
            Locale::Ja => Language::Ja,
            Locale::En => Language::En,
            Locale::Auto => detected.map_or(Language::En, Language::from_tag),
        }
    }
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Ja => "ja",
            Language::En => "en",
        }
    }

    /// 言語タグの言語の部分で決める。日本語以外は英語
    pub fn from_tag(tag: &str) -> Language {
        let lang = tag.split(['-', '_', '.', '@']).next().unwrap_or("");
        if lang.eq_ignore_ascii_case("ja") {
            Language::Ja
        } else {
            Language::En
        }
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown locale: {0} (auto, ja, en)")]
pub struct UnknownLocale(pub String);

impl FromStr for Locale {
    type Err = UnknownLocale;

    fn from_str(s: &str) -> Result<Locale, UnknownLocale> {
        Locale::ALL
            .into_iter()
            .find(|l| l.as_str() == s)
            .ok_or_else(|| UnknownLocale(s.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_known_values() {
        assert_eq!("auto".parse(), Ok(Locale::Auto));
        assert_eq!("ja".parse(), Ok(Locale::Ja));
        assert_eq!("en".parse(), Ok(Locale::En));
        assert!("ja-JP".parse::<Locale>().is_err());
        assert!("".parse::<Locale>().is_err());
    }

    #[test]
    fn auto_follows_the_detected_tag() {
        assert_eq!(Locale::Auto.resolve(Some("ja_JP.UTF-8")), Language::Ja);
        assert_eq!(Locale::Auto.resolve(Some("ja-JP")), Language::Ja);
        assert_eq!(Locale::Auto.resolve(Some("JA")), Language::Ja);
        assert_eq!(Locale::Auto.resolve(Some("en-US")), Language::En);
        assert_eq!(Locale::Auto.resolve(Some("de_DE.UTF-8")), Language::En);
        assert_eq!(Locale::Auto.resolve(Some("jav")), Language::En);
        assert_eq!(Locale::Auto.resolve(None), Language::En);
    }

    #[test]
    fn explicit_values_ignore_the_environment() {
        assert_eq!(Locale::Ja.resolve(Some("en-US")), Language::Ja);
        assert_eq!(Locale::En.resolve(Some("ja-JP")), Language::En);
    }
}
