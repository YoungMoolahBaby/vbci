//! `diet/`: what decides each food's vegan and vegetarian answers. Six files, each with its own
//! schema: the class of each USDA category, the groups of the organisms Foundation foods record,
//! naming rules within a category, exceptions for single foods, the names of foods from animals
//! in a recipe line that finds no food, and what to check in a food left unknown.

use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// An answer for one diet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Yes,
    No,
    Unknown,
}

impl Answer {
    pub fn as_str(self) -> &'static str {
        match self {
            Answer::Yes => "yes",
            Answer::No => "no",
            Answer::Unknown => "unknown",
        }
    }
}

/// The class of a USDA category, which gives its foods' answers when nothing above it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Plant,
    DairyAndEgg,
    Flesh,
    Mixed,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Class::Plant => "plant",
            Class::DairyAndEgg => "dairy_and_egg",
            Class::Flesh => "flesh",
            Class::Mixed => "mixed",
        }
    }
}

/// The group of an organism a Foundation food records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Organism {
    Animal,
    Plant,
    Fungus,
}

impl Organism {
    pub fn as_str(self) -> &'static str {
        match self {
            Organism::Animal => "animal",
            Organism::Plant => "plant",
            Organism::Fungus => "fungus",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DietCategory {
    /// USDA's description of the category, word for word.
    pub description: String,
    pub class: Class,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Taxon {
    /// The NCBI Taxonomy id, as `NCBITaxon_<digits>`.
    pub id: String,
    pub name: String,
    pub group: Organism,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The category the rule applies within, as USDA describes it.
    pub category: String,
    /// The start of USDA's name for a food, exactly, case and all.
    pub starts_with: String,
    pub vegan: Option<Answer>,
    pub vegetarian: Option<Answer>,
    pub why: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub fdc_id: u32,
    /// USDA's name for the food, word for word.
    pub description: String,
    pub vegan: Option<Answer>,
    pub vegetarian: Option<Answer>,
    pub why: String,
}

/// Names of foods from animals, and which diets each rules out.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animal {
    /// Lowercase, with single spaces.
    pub names: Vec<String>,
    pub vegan: Option<Answer>,
    pub vegetarian: Option<Answer>,
    /// What to check of such a food, where `vegetarian` gives no answer: if it holds, it is.
    pub vegetarian_if: Option<String>,
    pub why: String,
}

/// What to check in foods left unknown: a food each of these holds of is fit for its diet.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub vegan_if: Option<String>,
    pub vegetarian_if: Option<String>,
    pub foods: Vec<Checked>,
}

/// What a few makes of foods hold, for a cook to look for on the label. Each food's answer stands.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub says: String,
    pub foods: Vec<Checked>,
}

/// A food a check or a note is of.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checked {
    pub fdc_id: u32,
    /// USDA's name for the food, word for word.
    pub description: String,
}

/// Whether `text` is written as a report reads it, after a food's name and a colon: one line, with
/// no space at its ends and no full stop.
pub(crate) fn is_condition(text: &str) -> bool {
    !text.is_empty() && text == text.trim() && !text.contains('\n') && !text.ends_with('.')
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChecksFile {
    check: Vec<Check>,
    #[serde(default)]
    note: Vec<Note>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamesFile {
    beside: Vec<String>,
    animal: Vec<Animal>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoriesFile {
    category: Vec<DietCategory>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaxaFile {
    taxon: Vec<Taxon>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    rule: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExceptionsFile {
    food: Vec<Exception>,
}

/// The six records of `diet/`, parsed and checked, with the text each was parsed from.
#[derive(Debug)]
pub struct Diet {
    pub categories: Vec<DietCategory>,
    pub taxa: Vec<Taxon>,
    pub rules: Vec<Rule>,
    pub exceptions: Vec<Exception>,
    pub animals: Vec<Animal>,
    /// The words that may stand beside an animal's name and leave it that food.
    pub beside: Vec<String>,
    pub checks: Vec<Check>,
    pub notes: Vec<Note>,
    /// Each file's path, relative to the repo root, and its text.
    pub files: Vec<(String, String)>,
}

impl Diet {
    /// The folder, relative to the repo root.
    pub const DIR: &'static str = "diet";
    /// The files the folder holds, and no others.
    pub const FILES: [&'static str; 6] = [
        "categories.toml",
        "taxa.toml",
        "rules.toml",
        "exceptions.toml",
        "names.toml",
        "checks.toml",
    ];

    /// Reads `diet/` under `root`, refusing a file the folder should not hold.
    pub fn load(root: &Path) -> Result<Diet, String> {
        let dir = root.join(Self::DIR);
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let name = entry
                .map_err(|e| format!("{}: {e}", dir.display()))?
                .file_name()
                .to_string_lossy()
                .into_owned();
            if !Self::FILES.contains(&name.as_str()) {
                return Err(format!(
                    "{}/{name}: not a diet record (the folder holds {})",
                    Self::DIR,
                    Self::FILES.join(", ")
                ));
            }
        }
        let mut texts = Vec::new();
        for file in Self::FILES {
            let path = dir.join(file);
            texts.push(fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        }
        Self::parse(std::array::from_fn(|i| texts[i].as_str()))
    }

    /// Parses the six records' texts, in the order of `FILES`, and checks the rules their
    /// comments state.
    pub fn parse(texts: [&str; 6]) -> Result<Diet, String> {
        let [categories, taxa, rules, exceptions, names, checks] = texts;
        let path = |file: &str| format!("{}/{file}", Self::DIR);
        let at = |file: &str, e: String| format!("{}: {e}", path(file));
        let c: CategoriesFile =
            toml::from_str(categories).map_err(|e| at(Self::FILES[0], e.to_string()))?;
        let t: TaxaFile = toml::from_str(taxa).map_err(|e| at(Self::FILES[1], e.to_string()))?;
        let r: RulesFile = toml::from_str(rules).map_err(|e| at(Self::FILES[2], e.to_string()))?;
        let x: ExceptionsFile =
            toml::from_str(exceptions).map_err(|e| at(Self::FILES[3], e.to_string()))?;
        let n: NamesFile = toml::from_str(names).map_err(|e| at(Self::FILES[4], e.to_string()))?;
        let k: ChecksFile =
            toml::from_str(checks).map_err(|e| at(Self::FILES[5], e.to_string()))?;
        let diet = Diet {
            categories: c.category,
            taxa: t.taxon,
            rules: r.rule,
            exceptions: x.food,
            animals: n.animal,
            beside: n.beside,
            checks: k.check,
            notes: k.note,
            files: Self::FILES
                .iter()
                .zip(texts)
                .map(|(file, text)| (path(file), text.to_string()))
                .collect(),
        };
        diet.check().map_err(|(file, e)| at(file, e))?;
        Ok(diet)
    }

    fn check(&self) -> Result<(), (&'static str, String)> {
        let [categories, taxa, rules, exceptions, names, checks] = Self::FILES;
        let mut seen = BTreeSet::new();
        for c in &self.categories {
            if c.description.trim().is_empty() {
                return Err((categories, "a category's description is empty".into()));
            }
            if !seen.insert(c.description.as_str()) {
                return Err((categories, format!("{:?} is listed twice", c.description)));
            }
        }
        let mut seen = BTreeSet::new();
        for t in &self.taxa {
            if !crate::is_ncbi_taxon(&t.id) {
                return Err((taxa, format!("{:?} is not NCBITaxon_<digits>", t.id)));
            }
            if t.name.trim().is_empty() {
                return Err((taxa, format!("{}: name is empty", t.id)));
            }
            if !seen.insert(t.id.as_str()) {
                return Err((taxa, format!("{} is listed twice", t.id)));
            }
        }
        let mut seen = BTreeSet::new();
        for r in &self.rules {
            let which = format!("{} / {:?}", r.category, r.starts_with);
            if r.category.trim().is_empty() || r.starts_with.is_empty() {
                return Err((
                    rules,
                    format!("{which}: a rule names a category and a start"),
                ));
            }
            if r.vegan.is_none() && r.vegetarian.is_none() {
                return Err((rules, format!("{which}: gives no answer")));
            }
            if r.why.trim().is_empty() {
                return Err((rules, format!("{which}: why is empty")));
            }
            if !seen.insert((r.category.as_str(), r.starts_with.as_str())) {
                return Err((rules, format!("{which}: listed twice")));
            }
        }
        let mut seen = BTreeSet::new();
        for x in &self.exceptions {
            if x.description.trim().is_empty() {
                return Err((exceptions, format!("{}: description is empty", x.fdc_id)));
            }
            if x.vegan.is_none() && x.vegetarian.is_none() {
                return Err((exceptions, format!("{}: gives no answer", x.fdc_id)));
            }
            if x.why.trim().is_empty() {
                return Err((exceptions, format!("{}: why is empty", x.fdc_id)));
            }
            if !seen.insert(x.fdc_id) {
                return Err((exceptions, format!("{} is listed twice", x.fdc_id)));
            }
        }
        let mut seen = BTreeSet::new();
        let written = |name: &str| {
            let words: Vec<&str> = name.split_whitespace().collect();
            !words.is_empty() && name == words.join(" ").to_lowercase()
        };
        for a in &self.animals {
            let Some(first) = a.names.first() else {
                return Err((names, "an animal has no names".into()));
            };
            for n in &a.names {
                if !written(n) {
                    return Err((
                        names,
                        format!("{n:?} is not lowercase words between single spaces"),
                    ));
                }
                if !seen.insert(n.as_str()) {
                    return Err((names, format!("{n:?} is listed twice")));
                }
            }
            let answers = [a.vegan, a.vegetarian];
            if answers.iter().all(Option::is_none) {
                return Err((names, format!("{first:?}: gives no answer")));
            }
            if answers.iter().flatten().any(|a| *a != Answer::No) {
                return Err((names, format!("{first:?}: a name answers no alone")));
            }
            if a.why.trim().is_empty() {
                return Err((names, format!("{first:?}: why is empty")));
            }
            if a.vegetarian_if.is_some() != a.vegetarian.is_none() {
                let e = "vegetarian_if is given where vegetarian is not, and only there";
                return Err((names, format!("{first:?}: {e}")));
            }
            if a.vegetarian_if.as_deref().is_some_and(|c| !is_condition(c)) {
                return Err((
                    names,
                    format!("{first:?}: vegetarian_if is not written as one"),
                ));
            }
        }
        for w in &self.beside {
            if !written(w) || w.contains(' ') || w == "or" {
                return Err((names, format!("beside {w:?} is not one lowercase word")));
            }
            if !seen.insert(w.as_str()) {
                return Err((names, format!("{w:?} is listed twice")));
            }
        }
        let mut seen = BTreeSet::new();
        for c in &self.checks {
            let Some(first) = c.foods.first().map(|f| f.fdc_id) else {
                return Err((checks, "a check is of no food".into()));
            };
            let ifs = [&c.vegan_if, &c.vegetarian_if];
            if ifs.iter().all(|c| c.is_none()) {
                return Err((checks, format!("{first}: says nothing to check")));
            }
            if ifs.into_iter().flatten().any(|c| !is_condition(c)) {
                return Err((checks, format!("{first}: a check is not written as one")));
            }
            for f in &c.foods {
                if f.description.trim().is_empty() {
                    return Err((checks, format!("{}: description is empty", f.fdc_id)));
                }
                if !seen.insert(f.fdc_id) {
                    return Err((checks, format!("{} is listed twice", f.fdc_id)));
                }
            }
        }
        // A food with a check is left unknown, so it has no note.
        for n in &self.notes {
            let Some(first) = n.foods.first().map(|f| f.fdc_id) else {
                return Err((checks, "a note is of no food".into()));
            };
            if !is_condition(&n.says) {
                return Err((checks, format!("{first}: a note is not written as one")));
            }
            for f in &n.foods {
                if f.description.trim().is_empty() {
                    return Err((checks, format!("{}: description is empty", f.fdc_id)));
                }
                if !seen.insert(f.fdc_id) {
                    return Err((checks, format!("{} is listed twice", f.fdc_id)));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATEGORIES: &str = "[[category]]\ndescription = \"Vegetables\"\nclass = \"plant\"\n";
    const TAXA: &str =
        "[[taxon]]\nid = \"NCBITaxon_33208\"\nname = \"Metazoa\"\ngroup = \"animal\"\n";
    const RULES: &str = "[[rule]]\ncategory = \"Vegetables\"\nstarts_with = \"Potatoes, mashed\"\nvegan = \"unknown\"\nwhy = \"Milk.\"\n";
    const EXCEPTIONS: &str =
        "[[food]]\nfdc_id = 1\ndescription = \"A\"\nvegan = \"no\"\nwhy = \"Butter.\"\n";

    const NAMES: &str = "beside = [\"thighs\"]\n\n[[animal]]\nnames = [\"chicken\", \"sea bass\"]\nvegan = \"no\"\nvegetarian = \"no\"\nwhy = \"Flesh.\"\n";

    const CHECKS: &str = "[[check]]\nvegan_if = \"made without milk\"\nfoods = [{ fdc_id = 2, description = \"B\" }]\n";

    fn refused(texts: [&str; 6], file: &str, why: &str) {
        let err = Diet::parse(texts).expect_err("refused");
        assert!(
            err.starts_with(&format!("diet/{file}")),
            "{err:?} is not about {file}"
        );
        assert!(err.contains(why), "{err:?} does not say {why:?}");
    }

    fn with(text: &str, old: &str, new: &str) -> String {
        assert_eq!(text.matches(old).count(), 1, "{old:?}");
        text.replace(old, new)
    }

    #[test]
    fn good_diet_records_load() {
        let d = Diet::parse([CATEGORIES, TAXA, RULES, EXCEPTIONS, NAMES, CHECKS]).unwrap();
        assert_eq!(d.categories[0].class, Class::Plant);
        assert_eq!(d.taxa[0].group, Organism::Animal);
        assert_eq!(d.rules[0].vegan, Some(Answer::Unknown));
        assert_eq!(d.exceptions[0].vegetarian, None);
        assert_eq!(d.animals[0].names, ["chicken", "sea bass"]);
        assert_eq!(d.beside, ["thighs"]);
        assert_eq!(d.files[4].0, "diet/names.toml");
        assert_eq!(d.checks[0].vegan_if.as_deref(), Some("made without milk"));
        assert_eq!(d.checks[0].foods[0].fdc_id, 2);
    }

    #[test]
    fn a_diet_record_refuses_a_key_or_value_it_does_not_know() {
        let c = with(
            CATEGORIES,
            "class = \"plant\"",
            "class = \"plant\"\nnote = \"x\"",
        );
        refused(
            [&c, TAXA, RULES, EXCEPTIONS, NAMES, CHECKS],
            "categories.toml",
            "unknown field `note`",
        );
        let c = with(CATEGORIES, "\"plant\"", "\"vegetable\"");
        refused(
            [&c, TAXA, RULES, EXCEPTIONS, NAMES, CHECKS],
            "categories.toml",
            "unknown variant",
        );
        let t = with(TAXA, "\"animal\"", "\"bird\"");
        refused(
            [CATEGORIES, &t, RULES, EXCEPTIONS, NAMES, CHECKS],
            "taxa.toml",
            "unknown variant",
        );
        let r = with(RULES, "\"unknown\"", "\"maybe\"");
        refused(
            [CATEGORIES, TAXA, &r, EXCEPTIONS, NAMES, CHECKS],
            "rules.toml",
            "unknown variant",
        );
        let x = with(
            EXCEPTIONS,
            "vegan = \"no\"",
            "vegan = \"no\"\nreviewed = true",
        );
        refused(
            [CATEGORIES, TAXA, RULES, &x, NAMES, CHECKS],
            "exceptions.toml",
            "unknown field `reviewed`",
        );
        let n = with(NAMES, "names = ", "note = \"x\"\nnames = ");
        refused(
            [CATEGORIES, TAXA, RULES, EXCEPTIONS, &n, CHECKS],
            "names.toml",
            "unknown field `note`",
        );
    }

    #[test]
    fn a_rule_or_exception_gives_an_answer_and_a_reason() {
        let r = with(RULES, "vegan = \"unknown\"\n", "");
        refused(
            [CATEGORIES, TAXA, &r, EXCEPTIONS, NAMES, CHECKS],
            "rules.toml",
            "gives no answer",
        );
        let r = with(RULES, "why = \"Milk.\"", "why = \" \"");
        refused(
            [CATEGORIES, TAXA, &r, EXCEPTIONS, NAMES, CHECKS],
            "rules.toml",
            "why is empty",
        );
        let x = with(EXCEPTIONS, "vegan = \"no\"\n", "");
        refused(
            [CATEGORIES, TAXA, RULES, &x, NAMES, CHECKS],
            "exceptions.toml",
            "gives no answer",
        );
        let x = with(EXCEPTIONS, "why = \"Butter.\"", "why = \"\"");
        refused(
            [CATEGORIES, TAXA, RULES, &x, NAMES, CHECKS],
            "exceptions.toml",
            "why is empty",
        );
    }

    #[test]
    fn diet_records_list_each_thing_once() {
        let c = format!("{CATEGORIES}{CATEGORIES}");
        refused(
            [&c, TAXA, RULES, EXCEPTIONS, NAMES, CHECKS],
            "categories.toml",
            "listed twice",
        );
        let t = format!("{TAXA}{TAXA}");
        refused(
            [CATEGORIES, &t, RULES, EXCEPTIONS, NAMES, CHECKS],
            "taxa.toml",
            "listed twice",
        );
        let r = format!("{RULES}{RULES}");
        refused(
            [CATEGORIES, TAXA, &r, EXCEPTIONS, NAMES, CHECKS],
            "rules.toml",
            "listed twice",
        );
        let x = format!("{EXCEPTIONS}{EXCEPTIONS}");
        refused(
            [CATEGORIES, TAXA, RULES, &x, NAMES, CHECKS],
            "exceptions.toml",
            "listed twice",
        );
    }

    #[test]
    fn a_name_of_an_animal_says_no_alone_and_is_written_as_a_line_s_is_read() {
        let both = "vegan = \"no\"\nvegetarian = \"no\"\n";
        for (old, new, why) in [
            (
                "[\"chicken\", \"sea bass\"]",
                "[]",
                "an animal has no names",
            ),
            ("\"sea bass\"", "\"sea  bass\"", "is not lowercase words"),
            ("\"sea bass\"", "\"Sea bass\"", "is not lowercase words"),
            ("\"sea bass\"", "\"\"", "is not lowercase words"),
            ("\"sea bass\"", "\"chicken\"", "\"chicken\" is listed twice"),
            (both, "", "\"chicken\": gives no answer"),
            (
                both,
                "vegan = \"yes\"\n",
                "\"chicken\": a name answers no alone",
            ),
            (
                both,
                "vegan = \"no\"\nvegetarian = \"unknown\"\n",
                "answers no alone",
            ),
            ("\"Flesh.\"", "\" \"", "\"chicken\": why is empty"),
            // What to check, exactly where the name leaves vegetarian unknown.
            (both, "vegan = \"no\"\n", "vegetarian_if is given where"),
            (
                "why = \"Flesh",
                "vegetarian_if = \"plucked\"\nwhy = \"Flesh",
                "vegetarian_if is given where",
            ),
            (
                both,
                "vegan = \"no\"\nvegetarian_if = \"plucked.\"\n",
                "vegetarian_if is not written as one",
            ),
            (
                "[\"thighs\"]",
                "[\"bone in\"]",
                "\"bone in\" is not one lowercase word",
            ),
            (
                "[\"thighs\"]",
                "[\"Thighs\"]",
                "\"Thighs\" is not one lowercase word",
            ),
            (
                "[\"thighs\"]",
                "[\"or\"]",
                "\"or\" is not one lowercase word",
            ),
            (
                "[\"thighs\"]",
                "[\"thighs\", \"thighs\"]",
                "\"thighs\" is listed twice",
            ),
            (
                "[\"thighs\"]",
                "[\"chicken\"]",
                "\"chicken\" is listed twice",
            ),
        ] {
            let n = with(NAMES, old, new);
            refused(
                [CATEGORIES, TAXA, RULES, EXCEPTIONS, &n, CHECKS],
                "names.toml",
                why,
            );
        }
    }

    #[test]
    fn a_check_says_what_to_check_and_in_which_foods() {
        let food = "{ fdc_id = 2, description = \"B\" }";
        let twice = format!("{food}, {food}");
        for (old, new, why) in [
            (
                "vegan_if = \"made without milk\"\n",
                "",
                "2: says nothing to check",
            ),
            (
                "\"made without milk\"",
                "\"\"",
                "2: a check is not written as one",
            ),
            (
                "without milk\"",
                "without milk.\"",
                "2: a check is not written as one",
            ),
            (
                "without milk\"",
                "without milk \"",
                "2: a check is not written as one",
            ),
            (
                "without milk\"",
                "without\\nmilk\"",
                "2: a check is not written as one",
            ),
            (food, "", "a check is of no food"),
            (food, twice.as_str(), "2 is listed twice"),
            ("\"B\"", "\" \"", "2: description is empty"),
            ("vegan_if", "why = \"x\"\nvegan_if", "unknown field `why`"),
        ] {
            let k = with(CHECKS, old, new);
            let texts = [CATEGORIES, TAXA, RULES, EXCEPTIONS, NAMES, &k];
            refused(texts, "checks.toml", why);
        }
    }

    #[test]
    fn a_note_says_what_a_few_makes_hold_and_of_which_foods() {
        let noted = format!(
            "{CHECKS}\n[[note]]\nsays = \"some hold sugar\"\nfoods = [{{ fdc_id = 3, description = \"C\" }}]\n"
        );
        let texts = [CATEGORIES, TAXA, RULES, EXCEPTIONS, NAMES, &noted];
        let d = Diet::parse(texts).unwrap();
        assert_eq!(d.notes[0].says, "some hold sugar");
        assert_eq!(d.notes[0].foods[0].fdc_id, 3);
        let food = "{ fdc_id = 3, description = \"C\" }";
        let twice = format!("{food}, {food}");
        for (old, new, why) in [
            ("says = \"some hold sugar\"\n", "", "missing field `says`"),
            (
                "hold sugar\"",
                "hold sugar.\"",
                "3: a note is not written as one",
            ),
            (
                "\"some hold sugar\"",
                "\"\"",
                "3: a note is not written as one",
            ),
            (food, "", "a note is of no food"),
            (food, twice.as_str(), "3 is listed twice"),
            // One with something to check is unknown, and a note is of a yes.
            ("fdc_id = 3", "fdc_id = 2", "2 is listed twice"),
            ("\"C\"", "\" \"", "3: description is empty"),
            ("says", "vegan = \"yes\"\nsays", "unknown field `vegan`"),
        ] {
            let k = with(&noted, old, new);
            let texts = [CATEGORIES, TAXA, RULES, EXCEPTIONS, NAMES, &k];
            refused(texts, "checks.toml", why);
        }
    }

    #[test]
    fn a_taxon_is_named_by_its_ncbi_id() {
        for id in ["33208", "NCBITaxon_", "NCBITaxon_33a08", "ncbitaxon_33208"] {
            let t = with(TAXA, "NCBITaxon_33208", id);
            refused(
                [CATEGORIES, &t, RULES, EXCEPTIONS, NAMES, CHECKS],
                "taxa.toml",
                "is not NCBITaxon_<digits>",
            );
        }
    }

    #[test]
    fn the_diet_folder_holds_its_six_records_and_no_other_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let diet = Diet::load(&root).unwrap();
        assert!(diet.categories.len() >= 28 && diet.exceptions.len() >= 60);
        let scratch =
            std::env::temp_dir().join(format!("balaena-records-diet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(scratch.join(Diet::DIR)).unwrap();
        for file in Diet::FILES {
            fs::copy(
                root.join(Diet::DIR).join(file),
                scratch.join(Diet::DIR).join(file),
            )
            .unwrap();
        }
        assert!(Diet::load(&scratch).is_ok());
        fs::write(scratch.join(Diet::DIR).join("notes.md"), "x").unwrap();
        let err = Diet::load(&scratch).unwrap_err();
        fs::remove_dir_all(&scratch).unwrap();
        assert!(err.contains("diet/notes.md: not a diet record"), "{err}");
    }
}
