//! `without_usda.toml`: foods recipes name that no USDA food VBCI reads is, each with a review's
//! vegan and vegetarian answers and why. Such a food has no fdc_id, so no nutrients and no portions:
//! a line so named has its answers alone.
//!
//! And the kinds, names for any of several foods with nothing to say which, such as "nuts", whose
//! answers are true of each: they are read as a food without a USDA food is.
//!
//! And the labels, words that answer for a food VBCI does not have when its name starts with one:
//! "vegan butter".

use crate::{Answer, Diet, Ingredients, SharedNames, diet::is_condition};
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::Path};

/// A food no USDA food is, or a kind of them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unlisted {
    /// Lowercase, with single spaces; the first is the food's own.
    pub names: Vec<String>,
    pub vegan: Answer,
    /// What to check where `vegan` is unknown: if it holds, the answer is yes.
    pub vegan_if: Option<String>,
    pub vegetarian: Answer,
    /// The same of `vegetarian`.
    pub vegetarian_if: Option<String>,
    pub why: String,
}

/// A word that, starting a food's name, says which diets it is fit for.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// One lowercase word.
    pub word: String,
    pub vegan: Answer,
    /// What to check where `vegan` is unknown: if it holds, the answer is yes.
    pub vegan_if: Option<String>,
    pub vegetarian: Answer,
    /// The same of `vegetarian`.
    pub vegetarian_if: Option<String>,
    pub why: String,
}

/// The record, in its order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithoutUsda {
    pub label: Vec<Label>,
    pub food: Vec<Unlisted>,
    pub kind: Vec<Unlisted>,
}

impl WithoutUsda {
    /// The record's path, relative to the repo root.
    pub const PATH: &'static str = "without_usda.toml";

    /// Reads the record under `root`, with its text, and checks it against the names VBCI has.
    pub fn load(
        root: &Path,
        ingredients: &Ingredients,
        shared: &SharedNames,
        diet: &Diet,
    ) -> Result<(WithoutUsda, String), String> {
        let text = fs::read_to_string(root.join(Self::PATH))
            .map_err(|e| format!("{}: {e}", Self::PATH))?;
        Ok((Self::parse(&text, ingredients, shared, diet)?, text))
    }

    /// Parses the record's text and checks the rules its comments state.
    pub fn parse(
        text: &str,
        ingredients: &Ingredients,
        shared: &SharedNames,
        diet: &Diet,
    ) -> Result<WithoutUsda, String> {
        let at = |e: String| format!("{}: {e}", Self::PATH);
        let read: WithoutUsda = toml::from_str(text).map_err(|e| at(e.to_string()))?;
        let answers = |of: &str, vegan: Answer, vegetarian: Answer, why: &str| {
            if why.trim().is_empty() {
                return Err(at(format!("{of:?}: why is empty")));
            }
            // What is vegan is vegetarian, and what is not vegetarian is not vegan.
            if vegan == Answer::Yes && vegetarian != Answer::Yes
                || vegetarian == Answer::No && vegan != Answer::No
            {
                return Err(at(format!(
                    "{of:?}: its vegan answer is at odds with its vegetarian one"
                )));
            }
            Ok(())
        };
        let checks = |of: &str, diets: [(&str, Answer, &Option<String>); 2]| {
            for (diet, answer, check) in diets {
                if check.is_some() != (answer == Answer::Unknown) {
                    return Err(at(format!(
                        "{of:?}: {diet}_if is given where {diet} is unknown, and only there"
                    )));
                }
                if check.as_deref().is_some_and(|c| !is_condition(c)) {
                    return Err(at(format!("{of:?}: {diet}_if is not written as one")));
                }
            }
            Ok(())
        };
        let mut seen = BTreeSet::new();
        for l in &read.label {
            if !crate::is_name(&l.word) || l.word.contains(' ') {
                return Err(at(format!("label {:?} is not one lowercase word", l.word)));
            }
            if !seen.insert(&l.word) {
                return Err(at(format!("label {:?} is listed twice", l.word)));
            }
            answers(&l.word, l.vegan, l.vegetarian, &l.why)?;
            let vegan = ("vegan", l.vegan, &l.vegan_if);
            checks(
                &l.word,
                [vegan, ("vegetarian", l.vegetarian, &l.vegetarian_if)],
            )?;
        }
        let labels = seen;
        let mut seen = BTreeSet::new();
        for f in read.food.iter().chain(&read.kind) {
            let first = f
                .names
                .first()
                .ok_or_else(|| at("a food has no name".into()))?;
            for name in &f.names {
                if !crate::is_name(name) {
                    return Err(at(format!(
                        "name {name:?} is not lowercase with single spaces"
                    )));
                }
                if !seen.insert(name) {
                    return Err(at(format!("name {name:?} is listed twice")));
                }
                if labels.iter().any(|l| name.split(' ').next() == Some(l)) {
                    return Err(at(format!("name {name:?} starts with a label")));
                }
                let mut of = ingredients.ingredient.iter();
                if let Some(i) = of.find(|i| i.aliases.contains(name)) {
                    return Err(at(format!("{name:?} is an alias of {}", i.id)));
                }
                if shared.shared.iter().any(|s| s.names.contains(name)) {
                    return Err(at(format!("{name:?} is a shared name")));
                }
                if diet.animals.iter().any(|a| a.names.contains(name)) {
                    return Err(at(format!("{name:?} is a name of a food from an animal")));
                }
            }
            answers(first, f.vegan, f.vegetarian, &f.why)?;
            let vegan = ("vegan", f.vegan, &f.vegan_if);
            checks(
                first,
                [vegan, ("vegetarian", f.vegetarian, &f.vegetarian_if)],
            )?;
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "[[label]]\nword = \"vegan\"\nvegan = \"yes\"\nvegetarian = \"yes\"\nwhy = \"Asked.\"\n\n\
                        [[food]]\nnames = [\"nooch\", \"yeast flakes\"]\nvegan = \"unknown\"\n\
                        vegan_if = \"grown on beets\"\nvegetarian = \"yes\"\nwhy = \"A fungus.\"\n\n[[kind]]\n\
                        names = [\"nuts\"]\nvegan = \"yes\"\nvegetarian = \"yes\"\nwhy = \"Plants.\"\n";

    #[test]
    fn a_food_without_usda_has_a_name_of_its_own_answers_and_a_reason() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ingredients = Ingredients::load(&root).unwrap();
        let (shared, _) = SharedNames::load(&root, &ingredients).unwrap();
        let diet = Diet::load(&root).unwrap();
        let parse = |text: &str| WithoutUsda::parse(text, &ingredients, &shared, &diet);
        let read = parse(GOOD).unwrap();
        assert_eq!(read.food[0].names, ["nooch", "yeast flakes"]);
        assert_eq!(read.food[0].vegan, Answer::Unknown);
        assert_eq!(read.label[0].word, "vegan");
        for (from, to, why) in [
            ("yeast flakes", "Yeast flakes", "is not lowercase"),
            ("yeast flakes", "yeast  flakes", "is not lowercase"),
            ("yeast flakes", "nooch", "\"nooch\" is listed twice"),
            ("yeast flakes", "garlic", "\"garlic\" is an alias of garlic"),
            (
                "yeast flakes",
                "coriander",
                "\"coriander\" is a shared name",
            ),
            (
                "yeast flakes",
                "gammon",
                "\"gammon\" is a name of a food from an animal",
            ),
            ("yeast flakes", "vegan flakes", "starts with a label"),
            ("[\"nooch\", \"yeast flakes\"]", "[]", "a food has no name"),
            ("A fungus.", " ", "\"nooch\": why is empty"),
            ("Plants.", " ", "\"nuts\": why is empty"),
            // A kind's names and a food's are one list.
            ("\"nuts\"", "\"nooch\"", "\"nooch\" is listed twice"),
            ("Asked.", "", "\"vegan\": why is empty"),
            ("why = \"A fungus.\"\n", "", "missing field `why`"),
            ("\"unknown\"", "\"maybe\"", "unknown variant"),
            (
                "why = \"A",
                "note = \"x\"\nwhy = \"A",
                "unknown field `note`",
            ),
            (
                "word = \"vegan\"",
                "word = \"so vegan\"",
                "is not one lowercase word",
            ),
            // The food's two answers, where one rules the other out.
            (
                "\"unknown\"\nvegan_if = \"grown on beets\"\nvegetarian = \"yes\"",
                "\"yes\"\nvegetarian = \"unknown\"",
                "at odds",
            ),
            (
                "\"unknown\"\nvegan_if = \"grown on beets\"\nvegetarian = \"yes\"",
                "\"unknown\"\nvegetarian = \"no\"",
                "at odds",
            ),
            // What to check, exactly where an answer is unknown.
            (
                "vegan_if = \"grown on beets\"\n",
                "",
                "\"nooch\": vegan_if is given where vegan is unknown",
            ),
            (
                "why = \"A fungus",
                "vegetarian_if = \"dry\"\nwhy = \"A fungus",
                "\"nooch\": vegetarian_if is given where vegetarian is unknown",
            ),
            (
                "why = \"Asked",
                "vegan_if = \"dry\"\nwhy = \"Asked",
                "\"vegan\": vegan_if is given where vegan is unknown",
            ),
            (
                "on beets",
                "on beets.",
                "\"nooch\": vegan_if is not written as one",
            ),
        ] {
            let text = GOOD.replacen(from, to, 1);
            assert_ne!(text, GOOD, "{from}");
            let err = parse(&text).unwrap_err();
            assert!(err.contains(why), "{err:?} does not say {why:?}");
        }
        let (label, _) = GOOD.split_once("[[food]]").unwrap();
        let err = parse(&format!("{label}{GOOD}")).unwrap_err();
        assert!(err.contains("label \"vegan\" is listed twice"), "{err}");
        let (read, text) = WithoutUsda::load(&root, &ingredients, &shared, &diet).unwrap();
        assert!(
            read.food.len() >= 30 && read.kind.len() >= 5 && text.contains("nutritional yeast")
        );
    }
}
