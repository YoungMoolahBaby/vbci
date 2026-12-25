//! `names.toml`: the names recipes use for any of several ingredients, as "oil" is of any plain
//! oil and "coriander" of a leaf or a seed. A line so named is read as each of them, and nothing
//! picks one: its diet answer is the one they share, and its grams are the range over them.
//!
//! An alias, in `ingredients/`, names one ingredient alone; so no name here is one.
//!
//! And the names that are complete as they stand, for a line that gives a choice of foods: in "butter or
//! vegetable oil" butter is butter, while in "cashew or almond butter" cashew is not cashews.

use crate::Ingredients;
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::Path};

/// Names for any of the same several ingredients.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedName {
    /// Lowercase, with single spaces; each in one entry only.
    pub names: Vec<String>,
    /// The ids of the ingredients it may mean, two or more: each food USDA has that recipes
    /// commonly mean by it.
    pub ingredients: Vec<String>,
}

/// The names in `names.toml`, in its order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedNames {
    /// Names that, alone or ending a longer one, are complete beside an "or": the longer name on the
    /// other side does not finish them. Each is a name here or in `ingredients/`, or ends one.
    pub complete: Vec<String>,
    pub shared: Vec<SharedName>,
}

impl SharedNames {
    /// The record's path, relative to the repo root.
    pub const PATH: &'static str = "names.toml";

    /// Reads the record under `root`, with its text, and checks it against the ingredients.
    pub fn load(root: &Path, ingredients: &Ingredients) -> Result<(SharedNames, String), String> {
        let text = fs::read_to_string(root.join(Self::PATH))
            .map_err(|e| format!("{}: {e}", Self::PATH))?;
        Ok((Self::parse(&text, ingredients)?, text))
    }

    /// Parses the record's text and checks the rules its comments state.
    pub fn parse(text: &str, ingredients: &Ingredients) -> Result<SharedNames, String> {
        let at = |e: String| format!("{}: {e}", Self::PATH);
        let read: SharedNames = toml::from_str(text).map_err(|e| at(e.to_string()))?;
        let mut seen = BTreeSet::new();
        for s in &read.shared {
            let first = s
                .names
                .first()
                .ok_or_else(|| at("an entry has no name".into()))?;
            for name in &s.names {
                if !crate::is_name(name) {
                    return Err(at(format!(
                        "name {name:?} is not lowercase with single spaces"
                    )));
                }
                if !seen.insert(name) {
                    return Err(at(format!("name {name:?} is listed twice")));
                }
                let mut of = ingredients.ingredient.iter();
                if let Some(i) = of.find(|i| i.aliases.contains(name)) {
                    return Err(at(format!("{name:?} is an alias of {} alone", i.id)));
                }
            }
            let mut ids = BTreeSet::new();
            for id in &s.ingredients {
                if !ids.insert(id) {
                    return Err(at(format!("{first:?} lists {id} twice")));
                }
                if !ingredients.ingredient.iter().any(|i| &i.id == id) {
                    return Err(at(format!(
                        "{first:?} may be {id}, which is not in ingredients/"
                    )));
                }
            }
            if ids.len() < 2 {
                return Err(at(format!(
                    "{first:?} may be of fewer than two ingredients: one ingredient's name is its alias"
                )));
            }
        }
        let aliases = ingredients.ingredient.iter().flat_map(|i| &i.aliases);
        let names = aliases.chain(read.shared.iter().flat_map(|s| &s.names));
        let names: BTreeSet<&str> = names
            .flat_map(|n| {
                let ends = n.match_indices(' ').map(|(at, _)| &n[at + 1..]);
                ends.chain([n.as_str()])
            })
            .collect();
        let mut seen = BTreeSet::new();
        for name in &read.complete {
            if !crate::is_name(name) {
                return Err(at(format!(
                    "complete {name:?} is not lowercase with single spaces"
                )));
            }
            if !seen.insert(name) {
                return Err(at(format!("complete {name:?} is listed twice")));
            }
            if !names.contains(name.as_str()) {
                return Err(at(format!("complete {name:?} ends no name")));
            }
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ingredients() -> Ingredients {
        let file = |id: &str| {
            let text = format!(
                "name = \"{id}\"\naliases = [\"{id}\"]\n\n[organism]\nnone = \"x\"\n\n\
                 [origin]\nnone = \"x\"\n\n[[form]]\nstate = \"raw\"\nfdc_id = 1\n\
                 description = \"x\"\n"
            );
            (format!("{id}.toml"), text)
        };
        let mut files = ["corn-oil", "cilantro", "seed"].map(file);
        files[0].1 = files[0].1.replace("[\"corn-oil\"]", "[\"corn oil\"]");
        Ingredients::parse(&files).unwrap()
    }

    const GOOD: &str = "complete = [\"oil\"]\n\n[[shared]]\nnames = [\"coriander\", \"some coriander\"]\n\
                        ingredients = [\"cilantro\", \"seed\"]\n";

    #[test]
    fn a_shared_name_may_be_any_of_several_ingredients() {
        let i = ingredients();
        let read = SharedNames::parse(GOOD, &i).unwrap();
        for name in ["corn oil", "coriander", "seed"] {
            let text = GOOD.replacen("[\"oil\"]", &format!("[{name:?}]"), 1);
            assert!(SharedNames::parse(&text, &i).is_ok(), "{name}");
        }
        assert_eq!(read.shared[0].ingredients, ["cilantro", "seed"]);
        for (from, to, why) in [
            (
                "[\"cilantro\", \"seed\"]",
                "[\"seed\"]",
                "fewer than two ingredients",
            ),
            (
                "[\"cilantro\", \"seed\"]",
                "[\"seed\", \"seed\"]",
                "\"coriander\" lists seed twice",
            ),
            ("\"seed\"", "\"leaf\"", "leaf, which is not in ingredients/"),
            (
                "\"some coriander\"",
                "\"seed\"",
                "\"seed\" is an alias of seed alone",
            ),
            (
                "\"some coriander\"",
                "\"coriander\"",
                "\"coriander\" is listed twice",
            ),
            (
                "some coriander",
                "Some coriander",
                "is not lowercase with single spaces",
            ),
            (
                "[\"coriander\", \"some coriander\"]",
                "[]",
                "an entry has no name",
            ),
            ("names", "why = \"x\"\nnames", "unknown field `why`"),
            (
                "[\"oil\"]",
                "[\"Oil\"]",
                "complete \"Oil\" is not lowercase",
            ),
            (
                "[\"oil\"]",
                "[\"oil\", \"oil\"]",
                "complete \"oil\" is listed twice",
            ),
            ("[\"oil\"]", "[\"corn\"]", "complete \"corn\" ends no name"),
        ] {
            let text = GOOD.replacen(from, to, 1);
            assert_ne!(text, GOOD, "{from}");
            let err = SharedNames::parse(&text, &i).unwrap_err();
            assert!(err.contains(why), "{err:?} does not say {why:?}");
        }
    }

    #[test]
    fn the_shared_names_on_disk_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ingredients = Ingredients::load(&root).unwrap();
        let (names, _) = SharedNames::load(&root, &ingredients).unwrap();
        assert!(names.shared.len() >= 5);
    }
}
