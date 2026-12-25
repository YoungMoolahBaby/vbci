//! `ingredients/<id>.toml`: VBCI's own ingredients, one file each. An ingredient has a name, the
//! aliases recipes may call it by, and one or more forms, each a state linked to one USDA food by
//! its fdc_id and USDA's name for it. The first form is the default, used when a recipe does not
//! say which state.
//!
//! An alias is another name for its ingredient's foods, not for a near one: a name USDA gives a food
//! of its own, such as Foundation's "Spinach, baby" or "Oil, olive, extra virgin", belongs to an
//! ingredient of its own. A review holds that, and a test in crates/warehouse stops an alias with a
//! word USDA's names for the foods do not have until one reads it.
//!
//! Every ingredient says, in its `[organism]` table, the organism it comes from by its NCBI
//! Taxonomy id and where that id is read from, or why it has none (decided with Jon, 2026-10-16):
//!
//! - a Foundation food, by `fdc_id` and USDA's name for it, whose "NCBI Taxon" USDA's data gives;
//! - else a Wikidata item `sources.toml` pins, by `wikidata`: the item's NCBI Taxonomy id, or that
//!   of the item its "natural product of taxon" names;
//! - or `none`, saying why: a mix of organisms, such as a broth, has none.
//!
//! Which food or item is the ingredient's organism's is a review's choice; that USDA's data or the
//! pinned item gives the taxon the file says, the warehouse's load checks.
//!
//! Every ingredient says, in its `[origin]` table, what it is made from (decided 2026-10-17, Jon:
//! "your call"):
//!
//! - `harvested = true`: nothing; it is a food as harvested, such as a lemon;
//! - `made_from`, the ingredients it is made from, such as lemon juice from lemons;
//! - or `none`, saying why: what it is made from is no ingredient, such as cow's milk for a cheese.
//!
//! Whether an ingredient is harvested, and what it is made from, is a review's choice. That each
//! ingredient it is made from is in `ingredients/` and has its organism where it has one, that
//! none leads back to it, and that a harvested ingredient has an organism, `parse` checks; that a
//! crop yields only a harvested ingredient, the warehouse's load.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The state an ingredient is in, as a recipe uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Raw,
    Dry,
    Cooked,
    Canned,
    Frozen,
    /// A product used as it is bought, such as an oil, a broth or a cheese.
    AsSold,
}

impl State {
    /// Every state, in the order the enum lists them.
    pub const ALL: [State; 6] = [
        State::Raw,
        State::Dry,
        State::Cooked,
        State::Canned,
        State::Frozen,
        State::AsSold,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            State::Raw => "raw",
            State::Dry => "dry",
            State::Cooked => "cooked",
            State::Canned => "canned",
            State::Frozen => "frozen",
            State::AsSold => "as_sold",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub state: State,
    pub fdc_id: u32,
    /// USDA's name for the food, word for word.
    pub description: String,
    /// For a canned food USDA weighs drained, the same food with its liquid, where USDA has it: a
    /// can's stated weight counts the liquid, and the two foods' portions in a can give the share
    /// of it that is the food.
    pub undrained: Option<Undrained>,
    /// USDA's portions of the food that measure it in another shape than recipes mean by its name,
    /// by their text word for word, such as cream's "cup, whipped": each weighs a line only where
    /// the line's words name it.
    #[serde(default)]
    pub if_named: Vec<String>,
    /// Where USDA's food is this one ground, cut or grown to another size, as its table salt is of
    /// kosher salt: the portions that weigh this one, by their text word for word, and no other
    /// does. Empty, none does, and only a line's own weight gives its grams. Left out, all do.
    pub only_portions: Option<Vec<String>>,
}

/// A canned food with its liquid, beside the drained one a form links.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Undrained {
    pub fdc_id: u32,
    /// USDA's name for the food, word for word.
    pub description: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IngredientFile {
    name: String,
    wikidata: Option<String>,
    aliases: Vec<String>,
    #[serde(default)]
    unclear_if: Vec<String>,
    organism: OrganismFile,
    origin: OriginFile,
    form: Vec<Form>,
}

/// An ingredient's `[organism]` table, as written: which keys go together is checked in `parse`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrganismFile {
    taxon: Option<String>,
    fdc_id: Option<u32>,
    description: Option<String>,
    wikidata: Option<String>,
    none: Option<String>,
}

/// The organism an ingredient comes from, by its NCBI Taxonomy id as `NCBITaxon_<digits>`, and
/// where that id is read from; or why the ingredient has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngredientOrganism {
    /// Read from the "NCBI Taxon" USDA's data gives a Foundation food, named by its fdc_id and
    /// USDA's name for it, word for word.
    Usda {
        taxon: String,
        fdc_id: u32,
        description: String,
    },
    /// Read from a Wikidata item, `Q<digits>`, which `sources.toml` pins.
    Wikidata { taxon: String, item: String },
    /// None, and why.
    None { why: String },
}

impl IngredientOrganism {
    /// The NCBI Taxonomy id, or None for an ingredient with no organism.
    pub fn taxon(&self) -> Option<&str> {
        match self {
            IngredientOrganism::Usda { taxon, .. } | IngredientOrganism::Wikidata { taxon, .. } => {
                Some(taxon)
            }
            IngredientOrganism::None { .. } => None,
        }
    }
}

impl OrganismFile {
    /// The table as an organism, refusing keys that do not go together: one place it is read
    /// from, a taxon with it unless it is none, and a description with an fdc_id alone.
    fn read(self) -> Result<IngredientOrganism, String> {
        let taxon = |t: Option<String>| -> Result<String, String> {
            let t = t.ok_or("organism: no taxon")?;
            if !crate::is_ncbi_taxon(&t) {
                return Err(format!("organism: taxon {t:?} is not NCBITaxon_<digits>"));
            }
            Ok(t)
        };
        if self.description.is_some() && self.fdc_id.is_none() {
            return Err("organism: a description goes with an fdc_id".into());
        }
        match (self.fdc_id, self.wikidata, self.none) {
            (Some(fdc_id), None, None) => {
                let description = self
                    .description
                    .filter(|d| !d.trim().is_empty())
                    .ok_or_else(|| format!("organism: food {fdc_id} has no description"))?;
                Ok(IngredientOrganism::Usda {
                    taxon: taxon(self.taxon)?,
                    fdc_id,
                    description,
                })
            }
            (None, Some(item), None) => {
                if !crate::is_wikidata_item(&item) {
                    return Err(format!("organism: wikidata {item:?} is not Q<digits>"));
                }
                Ok(IngredientOrganism::Wikidata {
                    taxon: taxon(self.taxon)?,
                    item,
                })
            }
            (None, None, Some(why)) => {
                if let Some(t) = self.taxon {
                    return Err(format!("organism: none, yet taxon {t:?}"));
                }
                if why.trim().is_empty() {
                    return Err("organism: none, with no reason".into());
                }
                Ok(IngredientOrganism::None { why })
            }
            _ => Err(
                "organism: read from one place: a Foundation food (fdc_id), a Wikidata item \
                 (wikidata), or none (none, saying why)"
                    .into(),
            ),
        }
    }
}

/// An ingredient's `[origin]` table, as written: which keys go together is checked in `parse`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginFile {
    harvested: Option<bool>,
    made_from: Option<Vec<String>>,
    none: Option<String>,
}

/// What an ingredient is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngredientOrigin {
    /// Nothing: it is a food as harvested.
    Harvested,
    /// The ids of the ingredients it is made from, in the file's order.
    MadeFrom(Vec<String>),
    /// What it is made from is no ingredient, and why.
    None { why: String },
}

impl OriginFile {
    /// The table as an origin, refusing keys that do not go together: one of the three, a
    /// harvested that is true, and a made_from that lists ingredients' ids, each once.
    fn read(self) -> Result<IngredientOrigin, String> {
        match (self.harvested, self.made_from, self.none) {
            (Some(true), None, None) => Ok(IngredientOrigin::Harvested),
            (Some(false), None, None) => {
                Err("origin: harvested = false says nothing: say what it is made from".into())
            }
            (None, Some(sources), None) => {
                if sources.is_empty() {
                    return Err("origin: made_from lists no ingredient".into());
                }
                let mut seen = BTreeSet::new();
                for s in &sources {
                    if !crate::is_id(s) {
                        return Err(format!("origin: made_from {s:?} is not an ingredient's id"));
                    }
                    if !seen.insert(s.as_str()) {
                        return Err(format!("origin: made_from lists {s} twice"));
                    }
                }
                Ok(IngredientOrigin::MadeFrom(sources))
            }
            (None, None, Some(why)) => {
                if why.trim().is_empty() {
                    return Err("origin: none, with no reason".into());
                }
                Ok(IngredientOrigin::None { why })
            }
            _ => Err(
                "origin: one of harvested = true, made_from (the ingredients it is made from), \
                 or none (none, saying why)"
                    .into(),
            ),
        }
    }
}

/// One ingredient, as its file holds it, with the id its file name gives it.
#[derive(Debug)]
pub struct Ingredient {
    /// The file's name without `.toml`: lowercase letters and digits, joined by single hyphens.
    pub id: String,
    pub name: String,
    /// A Wikidata item, as `Q<digits>`.
    pub wikidata: Option<String>,
    /// Lowercase, with single spaces; each names this ingredient alone.
    pub aliases: Vec<String>,
    /// Words for how a food is prepared that leave unclear which food its name means, such as
    /// "chopped" for tomatoes, sold in cans as often as cut fresh: a name with one finds the
    /// ingredient only where the line gives which of its forms.
    pub unclear_if: Vec<String>,
    pub organism: IngredientOrganism,
    pub origin: IngredientOrigin,
    /// First form first: the default.
    pub forms: Vec<Form>,
    /// The file's path, relative to the repo root, and its text.
    pub path: String,
    pub text: String,
}

/// Every ingredient in `ingredients/`, by id.
#[derive(Debug)]
pub struct Ingredients {
    pub ingredient: Vec<Ingredient>,
}

impl Ingredients {
    /// The folder, relative to the repo root.
    pub const DIR: &'static str = "ingredients";

    /// Reads every file in `ingredients/` under `root`, refusing one that is not `<id>.toml`.
    pub fn load(root: &Path) -> Result<Ingredients, String> {
        Self::parse(&crate::read_folder(root, Self::DIR)?)
    }

    /// Parses each `(file name, text)` and checks the rules the module's docs state, within each
    /// file and across them.
    pub fn parse(files: &[(String, String)]) -> Result<Ingredients, String> {
        let mut ingredient = Vec::new();
        let mut claimed: BTreeMap<String, String> = BTreeMap::new();
        for (file, text) in files {
            let path = format!("{}/{file}", Self::DIR);
            let id = file
                .strip_suffix(".toml")
                .filter(|id| crate::is_id(id))
                .ok_or_else(|| {
                    format!(
                        "{path}: an ingredient's file is named <id>.toml, its id lowercase letters and digits joined by hyphens"
                    )
                })?;
            let f: IngredientFile = toml::from_str(text).map_err(|e| format!("{path}: {e}"))?;
            let at = |e: String| format!("{path}: {e}");
            if f.name.trim().is_empty() {
                return Err(at("name is empty".into()));
            }
            if let Some(q) = &f.wikidata
                && !crate::is_wikidata_item(q)
            {
                return Err(at(format!("wikidata {q:?} is not Q<digits>")));
            }
            if f.aliases.is_empty() {
                return Err(at("no alias: a recipe could not name it".into()));
            }
            let mut own = BTreeSet::new();
            for alias in &f.aliases {
                let plain = !alias.is_empty()
                    && *alias == alias.to_lowercase()
                    && *alias == alias.split_whitespace().collect::<Vec<_>>().join(" ");
                if !plain {
                    return Err(at(format!(
                        "alias {alias:?} is not lowercase with single spaces"
                    )));
                }
                if !own.insert(alias.as_str()) {
                    return Err(at(format!("alias {alias:?} is listed twice")));
                }
                if let Some(other) = claimed.insert(alias.clone(), id.to_string()) {
                    return Err(at(format!(
                        "alias {alias:?} is claimed by ingredient {other} too"
                    )));
                }
            }
            let mut words = BTreeSet::new();
            for word in &f.unclear_if {
                if word.is_empty()
                    || word.contains(char::is_whitespace)
                    || *word != word.to_lowercase()
                {
                    return Err(at(format!("unclear_if {word:?} is not one lowercase word")));
                }
                if !words.insert(word) {
                    return Err(at(format!("unclear_if lists {word:?} twice")));
                }
            }
            if f.form.is_empty() {
                return Err(at("no form".into()));
            }
            let mut states = BTreeSet::new();
            for form in &f.form {
                if !states.insert(form.state.as_str()) {
                    return Err(at(format!(
                        "two forms are {}: one food per state",
                        form.state.as_str()
                    )));
                }
                if form.description.trim().is_empty() {
                    return Err(at(format!("{}: description is empty", form.fdc_id)));
                }
                let only = form.only_portions.as_deref();
                for (key, texts) in [
                    ("if_named", &form.if_named[..]),
                    ("only_portions", only.unwrap_or_default()),
                ] {
                    let mut portions = BTreeSet::new();
                    for text in texts {
                        if text.trim().is_empty() {
                            return Err(at(format!("{}: {key}: a text is empty", form.fdc_id)));
                        }
                        if !portions.insert(text) {
                            return Err(at(format!("{}: {key} lists {text:?} twice", form.fdc_id)));
                        }
                    }
                }
                if only.is_some() && !form.if_named.is_empty() {
                    return Err(at(format!(
                        "{}: has only_portions and if_named: only_portions says which weigh it",
                        form.fdc_id
                    )));
                }
                if let Some(u) = &form.undrained {
                    if form.state != State::Canned {
                        return Err(at(format!(
                            "form {}: only a canned form has undrained",
                            form.state.as_str()
                        )));
                    }
                    if u.fdc_id == form.fdc_id {
                        return Err(at(format!("{}: undrained is the form's food", u.fdc_id)));
                    }
                    if u.description.trim().is_empty() {
                        return Err(at(format!("{}: description is empty", u.fdc_id)));
                    }
                }
            }
            let organism = f.organism.read().map_err(at)?;
            let origin = f.origin.read().map_err(at)?;
            ingredient.push(Ingredient {
                id: id.to_string(),
                name: f.name,
                wikidata: f.wikidata,
                aliases: f.aliases,
                unclear_if: f.unclear_if,
                organism,
                origin,
                forms: f.form,
                path,
                text: text.clone(),
            });
        }
        check_origins(&ingredient)?;
        Ok(Ingredients { ingredient })
    }
}

/// Refuses a harvested ingredient with no organism, and an ingredient made from one that is not
/// there, whose organism is not its own where it has one, or that leads back to it.
fn check_origins(ingredients: &[Ingredient]) -> Result<(), String> {
    let by_id: BTreeMap<&str, &Ingredient> =
        ingredients.iter().map(|i| (i.id.as_str(), i)).collect();
    for i in ingredients {
        let at = |e: String| format!("{}: origin: {e}", i.path);
        let sources = match &i.origin {
            IngredientOrigin::Harvested if i.organism.taxon().is_none() => {
                return Err(at("harvested, yet no organism".into()));
            }
            IngredientOrigin::MadeFrom(sources) => sources,
            _ => continue,
        };
        for s in sources {
            let source = by_id
                .get(s.as_str())
                .ok_or_else(|| at(format!("made from {s}, which is not in ingredients/")))?;
            if let Some(taxon) = i.organism.taxon()
                && source.organism.taxon() != Some(taxon)
            {
                return Err(at(format!(
                    "made from {s}, whose organism is {}, not {taxon}",
                    source.organism.taxon().unwrap_or("none")
                )));
            }
        }
        if let Some(way) = way_back(&i.id, &by_id) {
            return Err(at(format!("made from itself, through {}", way.join(" → "))));
        }
    }
    Ok(())
}

/// A way from `id` back to itself through what each ingredient on it is made from, as the ids
/// along it, `id` first and last; None where there is none.
fn way_back(id: &str, by_id: &BTreeMap<&str, &Ingredient>) -> Option<Vec<String>> {
    fn walk(
        at: &str,
        id: &str,
        by_id: &BTreeMap<&str, &Ingredient>,
        way: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        let Some(IngredientOrigin::MadeFrom(sources)) = by_id.get(at).map(|i| &i.origin) else {
            return false;
        };
        for s in sources {
            way.push(s.clone());
            if s == id || (seen.insert(s.clone()) && walk(s, id, by_id, way, seen)) {
                return true;
            }
            way.pop();
        }
        false
    }
    let mut way = vec![id.to_string()];
    walk(id, id, by_id, &mut way, &mut BTreeSet::new()).then_some(way)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONION: &str = r#"name = "Onion"
aliases = ["onion", "onions"]

[organism]
taxon = "NCBITaxon_4679"
fdc_id = 790646
description = "Onions, yellow, raw"

[origin]
harvested = true

[[form]]
state = "raw"
fdc_id = 170000
description = "Onions, raw"

[[form]]
state = "cooked"
fdc_id = 170001
description = "Onions, cooked, boiled, drained, without salt"
"#;

    fn files(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(f, t)| (f.to_string(), t.to_string()))
            .collect()
    }

    fn refused(pairs: &[(&str, &str)], why: &str) {
        let err = Ingredients::parse(&files(pairs)).expect_err("refused");
        assert!(err.contains(why), "{err:?} does not say {why:?}");
    }

    fn with(old: &str, new: &str) -> String {
        assert_eq!(ONION.matches(old).count(), 1, "{old:?}");
        ONION.replace(old, new)
    }

    #[test]
    fn a_good_ingredient_loads_with_its_first_form_as_default() {
        let i = Ingredients::parse(&files(&[("onion.toml", ONION)])).unwrap();
        let onion = &i.ingredient[0];
        assert_eq!(
            (onion.id.as_str(), onion.path.as_str()),
            ("onion", "ingredients/onion.toml")
        );
        assert_eq!(onion.forms[0].state, State::Raw);
        assert_eq!(onion.aliases, ["onion", "onions"]);
    }

    #[test]
    fn an_ingredient_file_refuses_a_key_or_value_it_does_not_know() {
        refused(
            &[(
                "onion.toml",
                &with("name = \"Onion\"", "name = \"Onion\"\nnote = \"x\""),
            )],
            "unknown field `note`",
        );
        refused(
            &[("onion.toml", &with("state = \"raw\"", "state = \"fresh\""))],
            "unknown variant",
        );
        refused(
            &[(
                "onion.toml",
                &with("fdc_id = 170000", "fdc_id = 170000\ngrams = 1"),
            )],
            "unknown field `grams`",
        );
    }

    #[test]
    fn an_ingredient_is_named_by_its_file() {
        for file in [
            "Onion.toml",
            "onion",
            "red_onion.toml",
            "red--onion.toml",
            "-onion.toml",
            "notes.md",
        ] {
            refused(&[(file, ONION)], "named <id>.toml");
        }
        assert!(Ingredients::parse(&files(&[("red-onion-2.toml", ONION)])).is_ok());
    }

    #[test]
    fn an_alias_is_plain_and_names_one_ingredient() {
        refused(
            &[("onion.toml", &with("\"onions\"", "\"Onions\""))],
            "not lowercase with single spaces",
        );
        refused(
            &[("onion.toml", &with("\"onions\"", "\"red  onion\""))],
            "not lowercase with single spaces",
        );
        refused(
            &[("onion.toml", &with("\"onions\"", "\" onions\""))],
            "not lowercase with single spaces",
        );
        refused(
            &[("onion.toml", &with("\"onions\"", "\"onion\""))],
            "listed twice",
        );
        refused(
            &[(
                "onion.toml",
                &with("aliases = [\"onion\", \"onions\"]", "aliases = []"),
            )],
            "no alias",
        );
        let shallot = ONION.replace(
            "aliases = [\"onion\", \"onions\"]",
            "aliases = [\"shallot\", \"onions\"]",
        );
        refused(
            &[("onion.toml", ONION), ("shallot.toml", &shallot)],
            "alias \"onions\" is claimed by ingredient onion too",
        );
    }

    #[test]
    fn only_a_canned_form_names_another_food_undrained() {
        let undrained = |state: &str, food: &str| {
            let form = format!("state = \"{state}\"\nfdc_id = 170001\nundrained = {{ {food} }}");
            with("state = \"cooked\"\nfdc_id = 170001", &form)
        };
        let good = undrained(
            "canned",
            "fdc_id = 2, description = \"Onions, with liquid\"",
        );
        let i = Ingredients::parse(&files(&[("onion.toml", &good)])).unwrap();
        let named = i.ingredient[0].forms[1].undrained.as_ref();
        assert_eq!(named.map(|u| u.fdc_id), Some(2));
        for (state, food, why) in [
            (
                "cooked",
                "fdc_id = 2, description = \"x\"",
                "form cooked: only a canned form has undrained",
            ),
            (
                "canned",
                "fdc_id = 170001, description = \"x\"",
                "170001: undrained is the form's food",
            ),
            (
                "canned",
                "fdc_id = 2, description = \" \"",
                "2: description is empty",
            ),
            ("canned", "fdc_id = 2", "missing field `description`"),
            (
                "canned",
                "fdc_id = 2, description = \"x\", share = 0.5",
                "unknown field `share`",
            ),
        ] {
            refused(&[("onion.toml", &undrained(state, food))], why);
        }
    }

    #[test]
    fn a_form_lists_each_portion_to_name_once() {
        let named = |texts: &str| {
            let form = format!("state = \"cooked\"\nfdc_id = 170001\nif_named = [{texts}]");
            with("state = \"cooked\"\nfdc_id = 170001", &form)
        };
        let good = named("\"cup, whipped\", \"tbsp, whipped\"");
        let i = Ingredients::parse(&files(&[("onion.toml", &good)])).unwrap();
        assert!(i.ingredient[0].forms[0].if_named.is_empty());
        assert_eq!(
            i.ingredient[0].forms[1].if_named,
            ["cup, whipped", "tbsp, whipped"]
        );
        for (texts, why) in [
            ("\" \"", "170001: if_named: a text is empty"),
            ("\"cup\", \"cup\"", "170001: if_named lists \"cup\" twice"),
        ] {
            refused(&[("onion.toml", &named(texts))], why);
        }
    }

    /// The portions that alone weigh a form are listed once each, or as none; and not beside those
    /// that weigh it where a line names them.
    #[test]
    fn a_form_lists_each_portion_that_alone_weighs_it_once() {
        let only = |keys: &str| {
            let form = format!("state = \"cooked\"\nfdc_id = 170001\n{keys}");
            with("state = \"cooked\"\nfdc_id = 170001", &form)
        };
        for (keys, texts) in [
            ("", None),
            ("only_portions = []", Some(vec![])),
            ("only_portions = [\"cup\"]", Some(vec!["cup".to_string()])),
        ] {
            let i = Ingredients::parse(&files(&[("onion.toml", &only(keys))])).unwrap();
            assert_eq!(i.ingredient[0].forms[1].only_portions, texts, "{keys}");
        }
        for (keys, why) in [
            (
                "only_portions = [\" \"]",
                "170001: only_portions: a text is empty",
            ),
            (
                "only_portions = [\"cup\", \"cup\"]",
                "170001: only_portions lists \"cup\" twice",
            ),
            (
                "only_portions = []\nif_named = [\"cup\"]",
                "170001: has only_portions and if_named",
            ),
        ] {
            refused(&[("onion.toml", &only(keys))], why);
        }
    }

    /// An ingredient lists each word that leaves its name unclear once, as one lowercase word.
    #[test]
    fn an_ingredient_lists_each_unclear_word_once() {
        let listed = |words: &str| {
            let aliases = "aliases = [\"onion\", \"onions\"]\n";
            with(aliases, &format!("{aliases}unclear_if = [{words}]\n"))
        };
        let good = listed("\"chopped\", \"diced\"");
        let i = Ingredients::parse(&files(&[("onion.toml", &good)])).unwrap();
        assert_eq!(i.ingredient[0].unclear_if, ["chopped", "diced"]);
        let none = Ingredients::parse(&files(&[("onion.toml", ONION)])).unwrap();
        assert!(none.ingredient[0].unclear_if.is_empty());
        for (words, why) in [
            ("\"\"", "unclear_if \"\" is not one lowercase word"),
            (
                "\"Diced\"",
                "unclear_if \"Diced\" is not one lowercase word",
            ),
            ("\"finely diced\"", "is not one lowercase word"),
            ("\"diced\", \"diced\"", "unclear_if lists \"diced\" twice"),
        ] {
            refused(&[("onion.toml", &listed(words))], why);
        }
    }

    #[test]
    fn an_ingredient_has_one_food_per_state() {
        refused(
            &[("onion.toml", &with("state = \"cooked\"", "state = \"raw\""))],
            "two forms are raw",
        );
        let no_form = &ONION[..ONION.find("[[form]]").unwrap()];
        refused(&[("onion.toml", no_form)], "missing field `form`");
        refused(
            &[(
                "onion.toml",
                &with("description = \"Onions, raw\"", "description = \"\""),
            )],
            "description is empty",
        );
    }

    #[test]
    fn a_wikidata_item_is_q_and_digits() {
        for q in ["\"q42\"", "\"Q\"", "\"Q4x\"", "\"42\""] {
            refused(
                &[(
                    "onion.toml",
                    &with(
                        "name = \"Onion\"",
                        &format!("name = \"Onion\"\nwikidata = {q}"),
                    ),
                )],
                "is not Q<digits>",
            );
        }
        assert!(
            Ingredients::parse(&files(&[(
                "onion.toml",
                &with(
                    "name = \"Onion\"",
                    "name = \"Onion\"\nwikidata = \"Q23485\""
                )
            )]))
            .is_ok()
        );
    }

    /// `ONION`'s `[organism]` table.
    const ONION_ORGANISM: &str = "[organism]\ntaxon = \"NCBITaxon_4679\"\nfdc_id = 790646\ndescription = \"Onions, yellow, raw\"\n";

    /// `ONION` with its `[organism]` table replaced by `table`.
    fn with_organism(table: &str) -> String {
        with(ONION_ORGANISM, table)
    }

    fn organism(text: &str) -> Result<IngredientOrganism, String> {
        Ingredients::parse(&files(&[("onion.toml", text)]))
            .map(|i| i.ingredient.into_iter().next().unwrap().organism)
    }

    /// An organism is read from one place, a Foundation food with USDA's name for it, a Wikidata
    /// item, or none with its reason; each but none has a taxon, and a description goes with a food
    /// alone. A file with no `[organism]` table is refused.
    #[test]
    fn an_ingredient_names_its_organism_or_why_it_has_none() {
        let taxon = "taxon = \"NCBITaxon_4679\"\n";
        let food = "fdc_id = 790646\ndescription = \"Onions, yellow, raw\"\n";
        let item = "wikidata = \"Q23485\"\n";
        let none = "none = \"A mix.\"\n";
        assert_eq!(
            organism(ONION),
            Ok(IngredientOrganism::Usda {
                taxon: "NCBITaxon_4679".into(),
                fdc_id: 790646,
                description: "Onions, yellow, raw".into()
            })
        );
        assert_eq!(
            organism(&with_organism(&format!("[organism]\n{taxon}{item}"))),
            Ok(IngredientOrganism::Wikidata {
                taxon: "NCBITaxon_4679".into(),
                item: "Q23485".into()
            })
        );
        assert_eq!(
            organism(
                &with_organism(&format!("[organism]\n{none}"))
                    .replace("harvested = true", "none = \"Of several.\"")
            ),
            Ok(IngredientOrganism::None {
                why: "A mix.".into()
            })
        );
        for (table, why) in [
            (String::new(), "missing field `organism`"),
            (format!("[organism]\n{taxon}"), "read from one place"),
            (
                format!("[organism]\n{taxon}{food}{item}"),
                "read from one place",
            ),
            (
                format!("[organism]\n{taxon}{food}{none}"),
                "read from one place",
            ),
            (format!("[organism]\n{item}{none}"), "read from one place"),
            (
                format!("[organism]\n{taxon}fdc_id = 790646\n"),
                "organism: food 790646 has no description",
            ),
            (
                format!("[organism]\n{taxon}fdc_id = 790646\ndescription = \" \"\n"),
                "organism: food 790646 has no description",
            ),
            (
                format!("[organism]\n{taxon}{item}description = \"Onions\"\n"),
                "a description goes with an fdc_id",
            ),
            (
                format!("[organism]\n{none}description = \"Onions\"\n"),
                "a description goes with an fdc_id",
            ),
            (format!("[organism]\n{food}"), "organism: no taxon"),
            (format!("[organism]\n{item}"), "organism: no taxon"),
            (
                format!("[organism]\n{taxon}{none}"),
                "organism: none, yet taxon \"NCBITaxon_4679\"",
            ),
            (
                "[organism]\nnone = \" \"\n".into(),
                "organism: none, with no reason",
            ),
            (
                format!("[organism]\n{taxon}wikidata = \"q23485\"\n"),
                "organism: wikidata \"q23485\" is not Q<digits>",
            ),
            (
                format!("[organism]\n{taxon}{food}grade = \"trusted\"\n"),
                "unknown field `grade`",
            ),
        ] {
            refused(&[("onion.toml", &with_organism(&table))], why);
        }
    }

    /// An organism's taxon is written as `diet/taxa.toml` writes one, whichever place it is read
    /// from.
    #[test]
    fn an_organism_is_named_by_its_ncbi_id() {
        for bad in [
            "4679",
            "NCBITaxon_",
            "NCBITaxon_46x9",
            "ncbitaxon_4679",
            "NCBITaxon_ 4679",
        ] {
            for rest in [
                "fdc_id = 790646\ndescription = \"Onions, yellow, raw\"\n",
                "wikidata = \"Q23485\"\n",
            ] {
                refused(
                    &[(
                        "onion.toml",
                        &with_organism(&format!("[organism]\ntaxon = \"{bad}\"\n{rest}")),
                    )],
                    "is not NCBITaxon_<digits>",
                );
            }
        }
    }

    /// `ONION` with its `[origin]` table replaced by `table`.
    fn with_origin(table: &str) -> String {
        with("[origin]\nharvested = true\n", table)
    }

    fn origin(text: &str) -> Result<IngredientOrigin, String> {
        Ingredients::parse(&files(&[("onion.toml", text)]))
            .map(|i| i.ingredient.into_iter().next().unwrap().origin)
    }

    /// An origin is one of harvested, made from ingredients each listed once by its id, or none
    /// with its reason; harvested is never false. A file with no `[origin]` table is refused.
    #[test]
    fn an_ingredient_says_what_it_is_made_from() {
        let onion_too = files(&[
            ("onion.toml", ONION),
            (
                "onion-juice.toml",
                &with_origin("[origin]\nmade_from = [\"onion\"]\n")
                    .replace("[\"onion\", \"onions\"]", "[\"onion juice\"]"),
            ),
        ]);
        let i = Ingredients::parse(&onion_too).unwrap();
        assert_eq!(
            (&i.ingredient[0].origin, &i.ingredient[1].origin),
            (
                &IngredientOrigin::Harvested,
                &IngredientOrigin::MadeFrom(vec!["onion".into()])
            )
        );
        assert_eq!(
            origin(&with_origin("[origin]\nnone = \"From milk.\"\n")),
            Ok(IngredientOrigin::None {
                why: "From milk.".into()
            })
        );
        for (table, why) in [
            ("", "missing field `origin`"),
            ("[origin]\n", "origin: one of harvested = true"),
            (
                "[origin]\nharvested = true\nnone = \"x\"\n",
                "origin: one of harvested = true",
            ),
            (
                "[origin]\nharvested = true\nmade_from = [\"leek\"]\n",
                "origin: one of harvested = true",
            ),
            (
                "[origin]\nmade_from = [\"leek\"]\nnone = \"x\"\n",
                "origin: one of harvested = true",
            ),
            (
                "[origin]\nharvested = false\n",
                "origin: harvested = false says nothing",
            ),
            (
                "[origin]\nmade_from = []\n",
                "origin: made_from lists no ingredient",
            ),
            (
                "[origin]\nmade_from = [\"Leek\"]\n",
                "origin: made_from \"Leek\" is not an ingredient's id",
            ),
            (
                "[origin]\nmade_from = [\"leek\", \"leek\"]\n",
                "origin: made_from lists leek twice",
            ),
            ("[origin]\nnone = \" \"\n", "origin: none, with no reason"),
            (
                "[origin]\nharvested = true\ngrade = \"trusted\"\n",
                "unknown field `grade`",
            ),
        ] {
            refused(&[("onion.toml", &with_origin(table))], why);
        }
    }

    /// An ingredient whose id and one alias are `id`, with `organism` and `origin` as its tables.
    fn food(id: &str, organism: &str, origin: &str) -> (String, String) {
        (
            format!("{id}.toml"),
            with(ONION_ORGANISM, organism)
                .replace("[origin]\nharvested = true\n", origin)
                .replace("[\"onion\", \"onions\"]", &format!("[\"{id}\"]")),
        )
    }

    /// What an ingredient is made from is in `ingredients/`, has its organism where it has one, and
    /// does not lead back to it; a harvested ingredient has an organism.
    #[test]
    fn what_an_ingredient_is_made_from_is_there_shares_its_organism_and_leads_elsewhere() {
        let onion = ONION_ORGANISM;
        let leek = "[organism]\ntaxon = \"NCBITaxon_4681\"\nwikidata = \"Q1\"\n";
        let mix = "[organism]\nnone = \"A mix.\"\n";
        let harvested = "[origin]\nharvested = true\n";
        let from = |ids: &str| format!("[origin]\nmade_from = [{ids}]\n");
        let parse = |foods: &[(String, String)]| Ingredients::parse(foods).map(|_| ());
        let ok = [
            vec![
                food("a", onion, harvested),
                food("b", onion, &from("\"a\"")),
                food("c", onion, &from("\"b\"")),
            ],
            vec![
                food("a", onion, harvested),
                food("l", leek, harvested),
                food("m", mix, &from("\"a\", \"l\"")),
            ],
            vec![
                food("m", mix, "[origin]\nnone = \"From milk.\"\n"),
                food("n", mix, &from("\"m\"")),
            ],
        ];
        for foods in ok {
            assert_eq!(parse(&foods), Ok(()), "{foods:?}");
        }
        for (foods, why) in [
            (
                vec![food("b", onion, &from("\"a\""))],
                "ingredients/b.toml: origin: made from a, which is not in ingredients/",
            ),
            (
                vec![food("l", leek, harvested), food("b", onion, &from("\"l\""))],
                "ingredients/b.toml: origin: made from l, whose organism is NCBITaxon_4681, not NCBITaxon_4679",
            ),
            (
                vec![
                    food("m", mix, "[origin]\nnone = \"From milk.\"\n"),
                    food("b", onion, &from("\"m\"")),
                ],
                "ingredients/b.toml: origin: made from m, whose organism is none, not NCBITaxon_4679",
            ),
            (
                vec![food("m", mix, harvested)],
                "ingredients/m.toml: origin: harvested, yet no organism",
            ),
            (
                vec![food("a", onion, &from("\"a\""))],
                "ingredients/a.toml: origin: made from itself, through a → a",
            ),
            (
                vec![
                    food("a", onion, &from("\"b\"")),
                    food("b", onion, &from("\"c\"")),
                    food("c", onion, &from("\"a\"")),
                ],
                "ingredients/a.toml: origin: made from itself, through a → b → c → a",
            ),
            (
                vec![
                    food("a", onion, harvested),
                    food("b", onion, &from("\"a\", \"c\"")),
                    food("c", onion, &from("\"b\"")),
                ],
                "ingredients/b.toml: origin: made from itself, through b → c → b",
            ),
        ] {
            let err = parse(&foods).expect_err("refused");
            assert!(err.contains(why), "{err:?} does not say {why:?}");
        }
    }

    #[test]
    fn the_ingredients_on_disk_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let i = Ingredients::load(&root).unwrap();
        assert!(i.ingredient.len() >= 16);
        for id in [
            "red-lentils",
            "onion",
            "garlic",
            "olive-oil",
            "vegetable-broth",
            "cumin",
            "lemon-juice",
            "parmesan",
        ] {
            assert!(
                i.ingredient.iter().any(|g| g.id == id),
                "the red lentil soup needs {id}"
            );
        }
    }
}
