//! Lists of words that the code asks for, from the files in `src/words/`.
//!
//! The rules in `src/rules/` say what a word means wherever it stands. These lists are for
//! steps that look at more than the word. Each file has a struct with one field per list, so
//! that a list that is missing or misspelled fails the tests.

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Read a file of lists. The files are part of the program, and the tests read each one.
pub fn load<T: DeserializeOwned>(text: &str) -> T {
    toml::from_str(text).unwrap_or_else(|e| panic!("Bad list of words: {e}"))
}

/// A list of words, each of them once.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Words(Vec<String>);

impl TryFrom<Vec<String>> for Words {
    type Error = String;

    fn try_from(words: Vec<String>) -> Result<Self, String> {
        for (at, word) in words.iter().enumerate() {
            if words[..at].contains(word) {
                return Err(format!("`{word}` is there twice"));
            }
        }
        Ok(Self(words))
    }
}

impl Words {
    /// Whether the list has this word, written the same.
    pub fn has(&self, word: &str) -> bool {
        self.0.iter().any(|own| own == word)
    }

    /// The words, in the order of the file.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// The words for a regular expression: `season|saison`. A space stands for one or more,
    /// or underscores.
    pub fn alternatives(&self) -> String {
        let words = self.iter().map(regex::escape);
        let words: Vec<_> = words.map(|word| word.replace(' ', r"[\s_]+")).collect();
        words.join("|")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lists {
        folders: Words,
    }

    #[test]
    fn a_list_has_its_words() {
        let lists: Lists = load("folders = [\"movies\", \"tv\"]");
        assert!(lists.folders.has("tv"));
        assert!(!lists.folders.has("TV"));
    }

    /// The steps look for small letters, except in a list of capitals.
    #[test]
    fn words_are_in_small_letters() {
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/words")).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|ending| ending != "toml") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let lists: toml::Table = toml::from_str(&text).unwrap();
            for (name, list) in lists.iter().filter(|(name, _)| *name != "capitals") {
                let words = list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|w| w.as_str());
                let keys = list
                    .as_table()
                    .into_iter()
                    .flatten()
                    .map(|(key, _)| key.as_str());
                for word in words.chain(keys) {
                    assert_eq!(word, word.to_lowercase(), "{name} in {}", path.display());
                }
            }
        }
    }

    #[test]
    fn mistakes_in_a_list_are_errors() {
        for (text, error) in [
            ("folders = [\"tv\", \"tv\"]", "`tv` is there twice"),
            ("folder = [\"tv\"]", "unknown field `folder`"),
            ("", "missing field `folders`"),
        ] {
            let found = toml::from_str::<Lists>(text).unwrap_err().to_string();
            assert!(found.contains(error), "{found}");
        }
    }
}
