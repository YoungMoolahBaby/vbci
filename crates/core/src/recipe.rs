//! A recipe analysed against the export: each ingredient line's food, grams and diet answers, and
//! the recipe's nutrient totals and diet answers. cooklang parses the recipe; everything else comes
//! from the export's tables, so a user's recipe is analysed as one of VBCI's records is.
//!
//! How sure each number is comes from how it was reached, never typed: each line says how its grams
//! were reached, or why it has none; an amount the data does not pin to one number is the range of
//! what it gives (decided with Jon, 2026-10-12); and each total says how many lines it covers.

use crate::units::converter;
use crate::{Export, Table, Value};
use cooklang::convert::PhysicalQuantity;
use cooklang::error::SourceDiag;
use cooklang::metadata::Servings;
use cooklang::{
    Converter, CooklangParser, Extensions, IngredientReferenceTarget, Modifiers, Quantity, Timer,
    Value as Amount,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Where VBCI's recipes are, relative to the repo root: one `<name>.cook` file each.
pub const RECIPES_DIR: &str = "recipes";

/// Where each recipe's report is written, relative to the repo root: `<name>.md`.
pub const REPORTS_DIR: &str = "docs/recipes";

/// The states a form may be in, as the records write them (crates/records, `State`). A note names
/// one by its words, "as sold" for `as_sold`, or by one of `STATE_WORDS`.
pub const STATES: [&str; 6] = ["raw", "dry", "cooked", "canned", "frozen", "as_sold"];

/// Other words recipes write for a state, each with the state it names.
const STATE_WORDS: [(&str, &str); 3] = [("fresh", "raw"), ("dried", "dry"), ("tinned", "canned")];

/// Words a name is read past, for how the food is cut. A name after one of them is of its fresh food
/// as often as its dry one, "chopped thyme", so an ingredient whose default form is dry needs its
/// state too.
pub const CUT_WORDS: [&str; 10] = [
    "chopped",
    "cubed",
    "diced",
    "grated",
    "julienned",
    "minced",
    "shredded",
    "sliced",
    "slivered",
    "torn",
];

/// Other words a name is read past, for how the food is prepared. None makes another food of one:
/// "soft" and "hot" would ("soft tofu", "hot pepper"), so they are not here.
pub const OTHER_WORDS: [&str; 12] = [
    "beaten", "chilled", "cold", "cool", "ice-cold", "melted", "organic", "packed", "ripe",
    "sifted", "softened", "warm",
];

/// Words before a name that leave what its food is made of as it is, and not what it holds or
/// weighs: toasted almonds are almonds, and not the ones USDA weighed. A line so named has its
/// ingredient's diet answer, no USDA food and no grams. "Roasted", "salted", "pickled" and "mashed"
/// are not here: what is sold so may hold gelatine, sugar, wine vinegar or milk.
pub const SAME_DIET_WORDS: [&str; 23] = [
    "boiled",
    "coarse",
    "cracked",
    "crumbled",
    "crushed",
    "firm",
    "ground",
    "halved",
    "mini",
    "peeled",
    "pitted",
    "quartered",
    "rinsed",
    "seeded",
    "shelled",
    "squeezed",
    "thick",
    "thin",
    "toasted",
    "trimmed",
    "unsalted",
    "unsweetened",
    "whole",
];

/// The states a harvested food is in with nothing added. What is dried or canned may be sweetened.
const PLAIN_STATES: [&str; 3] = ["raw", "frozen", "cooked"];

/// Words and phrases a name is read past after a comma or in parentheses, as a note of the same
/// words is: what is done to the food, how it is cut, how much of it there is and what it is for.
/// None names a food, or a kind of one.
pub const END_WORDS: &[&str] = &[
    // What is done to it.
    "broken",
    "cleaned",
    "cored",
    "cracked",
    "crosswise",
    "crumbled",
    "crushed",
    "cut",
    "defrosted",
    "deseeded",
    "diagonally",
    "divided",
    "halved",
    "hulled",
    "husk removed",
    "husked",
    "juiced",
    "layers separated",
    "lengthwise",
    "peeled",
    "pitted",
    "pressed",
    "quartered",
    "refrigerated",
    "reserved",
    "rinsed",
    "scrambled",
    "scrubbed",
    "seeded",
    "seeds removed",
    "separated",
    "shaken",
    "shelled",
    "split",
    "squeezed",
    "stemmed",
    "stems removed",
    "thawed",
    "toasted",
    "trimmed",
    "unpeeled",
    "up",
    "washed",
    "whole",
    "zested",
    // How it is cut.
    "a",
    "bite size",
    "bite sized",
    "chunks",
    "cubes",
    "diagonal",
    "fine",
    "half",
    "in",
    "into",
    "long",
    "loosely",
    "matchsticks",
    "pieces",
    "rings",
    "rounds",
    "slice",
    "slices",
    "strips",
    "thick",
    "thin",
    "tightly",
    "wedges",
    "wide",
    // How much of it there is.
    "about",
    "approximately",
    "at least",
    "each",
    "from",
    "of",
    "or less",
    "or more",
    "to",
    // What it is for.
    "alternative",
    "as needed",
    "but recommended",
    "extra for",
    "for",
    "for the pan",
    "frying",
    "garnish",
    "garnishing",
    "greasing",
    "drizzling",
    "dusting",
    "brushing",
    "if desired",
    "if needed",
    "more for",
    "more to serve",
    "plus extra",
    "plus more",
    "recommended",
    "rolling",
    "serve",
    "serving",
    "sprinkling",
    "to serve",
    "to taste",
    "topping",
];

/// The units a number in such an end may be in.
const END_UNITS: [&str; 26] = [
    "c",
    "cm",
    "cup",
    "cups",
    "degrees",
    "f",
    "g",
    "gram",
    "grams",
    "inch",
    "inches",
    "kg",
    "lb",
    "lbs",
    "ml",
    "mm",
    "ounce",
    "ounces",
    "oz",
    "pound",
    "pounds",
    "tablespoon",
    "tablespoons",
    "tbsp",
    "teaspoons",
    "tsp",
];

/// Words read before one of those: "finely chopped".
const ADVERBS: [&str; 7] = [
    "coarsely", "finely", "freshly", "lightly", "roughly", "thinly", "very",
];

/// The word of `CUT_WORDS` or `OTHER_WORDS` that `word` is.
pub fn preparation(word: &str) -> Option<&'static str> {
    CUT_WORDS
        .into_iter()
        .chain(OTHER_WORDS)
        .find(|w| *w == word)
}

/// The state `word` names: its own word, or one of `STATE_WORDS`.
fn state_of(word: &str) -> Option<&'static str> {
    let said = STATE_WORDS.iter().find(|(w, _)| *w == word);
    said.map(|(_, state)| *state)
        .or_else(|| STATES.into_iter().find(|s| *s == word))
}

/// A line's name, as read: "frozen chopped spinach" is the alias "spinach", the state frozen and
/// the word "chopped".
#[derive(Debug, Default)]
struct Name {
    alias: String,
    state: Option<&'static str>,
    /// A size's name in it, as written: "small" in "small onion".
    size: Option<String>,
    /// Its words of `CUT_WORDS` and `OTHER_WORDS`, in order.
    words: Vec<&'static str>,
    /// Its first word of `SAME_DIET_WORDS`.
    beside: Option<&'static str>,
    /// Whether its end says the food is drained.
    drained: bool,
}

/// `word` without a plural's last letter.
fn singular(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

/// Whether `word` is a number, alone or with a unit of `END_UNITS`: "2", "½", "80g".
fn is_amount(word: &str) -> bool {
    let unit = word.trim_start_matches(char::is_numeric);
    unit.len() < word.len() && (unit.is_empty() || END_UNITS.contains(&unit))
}

/// Whether a note says the food is drained, and not first soaked, as dry beans are.
fn says_drained(note: &str) -> bool {
    let note = phrase(note);
    note.contains(" drained ") && !note.contains(" soaked ")
}

/// The rest of `text` after the word of `SAME_DIET_WORDS` it starts with, which `read` keeps.
fn beside<'a>(read: &mut Name, text: &'a str) -> Option<&'a str> {
    let mut words = SAME_DIET_WORDS.iter();
    let (word, rest) = words.find_map(|w| Some((*w, after(text, w)?)))?;
    read.beside = read.beside.or(Some(word));
    Some(rest)
}

/// The rest of `text` after `start`, where it starts with it as whole words.
fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(start)?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim_start())
}

/// A number as a recipe writes one in text: digits, "1.5", "3/4", "1 1/2", "¾" or "1¼".
fn number_in(text: &str) -> Option<f64> {
    let digits = |s: &str| {
        let plain = s.starts_with(|c: char| c.is_ascii_digit())
            && s.chars().all(|c| c.is_ascii_digit() || c == '.');
        plain.then(|| s.parse::<f64>().ok()).flatten()
    };
    let text = text.trim();
    let last = text.chars().next_back()?;
    let part = match last {
        '½' => 1.0 / 2.0,
        '⅓' => 1.0 / 3.0,
        '⅔' => 2.0 / 3.0,
        '¼' => 1.0 / 4.0,
        '¾' => 3.0 / 4.0,
        '⅛' => 1.0 / 8.0,
        '⅜' => 3.0 / 8.0,
        '⅝' => 5.0 / 8.0,
        '⅞' => 7.0 / 8.0,
        _ => {
            let Some((over, under)) = text.split_once('/') else {
                return digits(text);
            };
            let (whole, over) = over.trim().rsplit_once(' ').unwrap_or(("0", over));
            let under = digits(under.trim()).filter(|n| *n > 0.0)?;
            return Some(digits(whole.trim())? + digits(over.trim())? / under);
        }
    };
    let whole = text[..text.len() - last.len_utf8()].trim();
    match whole {
        "" => Some(part),
        _ => Some(digits(whole)? + part),
    }
}

/// The amount in text cooklang reads as no number: one number, or two with "to" or a dash between.
fn amount_in(text: &str) -> Option<Range> {
    if let Some(n) = number_in(text) {
        return Some(Range::one(n));
    }
    let (low, high) = [" to ", "-", "\u{2013}"]
        .into_iter()
        .find_map(|between| text.split_once(between))?;
    let (low, high) = (number_in(low)?, number_in(high)?);
    (low <= high).then_some(Range { low, high })
}

/// An amount that may not be one number: its least and its greatest, equal when it is one. Every
/// amount here is 0 or more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub low: f64,
    pub high: f64,
}

impl Range {
    fn one(x: f64) -> Range {
        Range { low: x, high: x }
    }

    /// From the least to the greatest of `xs`, which is not empty.
    fn of(xs: &[f64]) -> Range {
        Range {
            low: xs.iter().copied().fold(f64::INFINITY, f64::min),
            high: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        }
    }

    fn times(self, k: Range) -> Range {
        Range {
            low: self.low * k.low,
            high: self.high * k.high,
        }
    }

    /// The range that holds both.
    fn over(self, o: Range) -> Range {
        Range {
            low: self.low.min(o.low),
            high: self.high.max(o.high),
        }
    }

    fn plus(self, o: Range) -> Range {
        Range {
            low: self.low + o.low,
            high: self.high + o.high,
        }
    }
}

/// A line's grams with how they were reached, or why it has none.
pub type Weighed = Result<(Range, How), NoGrams>;

/// How a line's grams were reached.
#[derive(Debug, Clone, PartialEq)]
pub enum How {
    /// Its unit is a mass unit: grams by the unit's definition, in cooklang's bundled units.
    Mass,
    /// The food's USDA portions in its unit, by their texts.
    Portions(Vec<String>),
    /// Of the food's USDA portions in its unit, which disagree, those whose text holds its note's
    /// words as one run, in their order.
    PortionsByNote(Vec<String>),
    /// Of the food's USDA portions in its unit, which disagree, those whose text holds the words
    /// its unit has beside the unit's name ("large slices") as one run, in their order.
    PortionsByUnit(Vec<String>),
    /// Of the food's USDA portions in its unit, which disagree, those whose text holds a word its
    /// name has for how the food is prepared ("chopped onion").
    PortionsByName(Vec<String>),
    /// Its unit gives a size before a count unit's name ("large cloves"), and no text of the food's
    /// USDA portions in that unit tells them apart by it: all of them, as the other says.
    Unsized(String, Box<How>),
    /// Its unit is a pack that gives its weight ("28-oz can"): that weight, by the pack's count
    /// unit.
    Pack(String),
    /// Its unit is a pack that gives its weight, and USDA weighs the food drained: that weight, by
    /// the pack's count unit, times the grams of USDA's can of the food over those of the same can
    /// with its liquid.
    PackDrained(String, f64, f64),
    /// The food has no portion in its volume unit: grams per millilitre from the food's portions in
    /// other volume units, by their texts.
    Density(Vec<String>),
    /// Its amount has no unit and its name has none (`ingredient_alias_unit`), so it counts whole
    /// items: the food's USDA portions in the count units one of which is one whole item, by their
    /// texts.
    Whole(Vec<String>),
    /// Of the food's USDA portions of one whole item, which disagree, those whose text holds its
    /// note's words as one run, in their order.
    WholeByNote(Vec<String>),
    /// Of the food's USDA portions of one whole item, which disagree, those whose text holds a word
    /// its name has for how the food is prepared.
    WholeByName(Vec<String>),
    /// Its amount has no unit, and its name is an alias ending in a count unit's name, or starting
    /// with a size's: the food's USDA portions in that unit, as `Portions` or `PortionsByNote` say.
    Named(String, Box<How>),
    /// It may be any of several foods, whose grams differ: the range over them, with what each has,
    /// by its ingredient, in the line's order. One with no USDA portion for the line gives none, where
    /// another its name may as well mean has one.
    AnyOf(Vec<(String, Weighed)>),
}

/// Why a line has no grams.
#[derive(Debug, Clone, PartialEq)]
pub enum NoGrams {
    /// Its name is no ingredient's alias.
    NoIngredient,
    /// Its name gives a choice of foods, and this side of it may be cut short: "walnut" in "walnut or
    /// white vinegar".
    Short(String),
    /// Its name gives a choice of foods, and this side of it has none, or no grams, for this reason.
    Side(String, Box<NoGrams>),
    /// This word leaves unclear which USDA food it is, and nothing else in the line says.
    Unclear(String),
    /// Its note names a state its ingredient has no form in.
    NoForm(String),
    /// Its note names more than one state.
    States(Vec<String>),
    /// It has no amount.
    NoAmount,
    /// No USDA food VBCI reads is the food its name is of (`without_usda.toml`).
    NoUsda(String),
    /// Its amount is text, such as "to taste".
    TextAmount(String),
    /// Its amount has no unit and its name has none (`ingredient_alias_unit`), so it counts whole
    /// items, and the food has no USDA portion in a count unit one of which is one whole item.
    NoWhole,
    /// Its amount has no unit, its name is an alias ending in a count unit's name, or starting with
    /// a size's, and the food has no USDA portion in that unit.
    NoNamedPortion(String),
    /// Its unit is no mass, volume or count unit.
    Unit(String),
    /// The food has no USDA portion in its unit, nor, for a volume unit, in any volume unit; or its
    /// unit is a pack that gives its weight, and the food is not one sold in it.
    NoPortion(String),
    /// The food's portions in its unit, or, where it has none, of one whole item, are of the food
    /// ground, cut or grown to another size (`ingredient_form_not_by`), as table salt's teaspoon is
    /// of kosher salt.
    OtherShape(Option<String>),
    /// Its unit is a pack that gives its weight, which counts the liquid USDA weighs the food
    /// without, and no record says what share of it that is.
    Drained(String),
}

/// The food a line is, with its diet answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Food {
    /// The ingredient's id.
    pub ingredient: String,
    pub state: String,
    pub fdc_id: i64,
    /// USDA's name for the food.
    pub description: String,
    pub vegan: String,
    pub vegan_basis: String,
    pub vegetarian: String,
    pub vegetarian_basis: String,
    /// What to check where an answer is unknown (`diet/checks.toml`): if it holds, the food is fit.
    pub vegan_if: Option<String>,
    pub vegetarian_if: Option<String>,
    /// What a few makes of it hold, to look for on the label (`diet/checks.toml`): its answers stand.
    pub on_label: Option<String>,
}

/// One ingredient line of a recipe.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The ingredient's name, as written.
    pub name: String,
    /// Its amount and unit, as cooklang writes them back ("1/2 cup").
    pub amount: Option<String>,
    pub note: Option<String>,
    /// Whether the recipe can be made without it, as it says.
    pub optional: bool,
    /// The food it is: none when its name or note finds none, and each it may be when its name is of
    /// several (`names.toml`) or gives a choice ("parsley or cilantro").
    pub foods: Vec<Food>,
    /// Where a food it is, or may be, is one no USDA food is, or its name starts with a label, or the
    /// line leaves open which of its ingredient's foods it is: each it may be, with its diet answers.
    pub known: Vec<Known>,
    /// What its name says where it finds no food, if anything.
    pub told: Option<Told>,
    /// Its grams and how they were reached, or why it has none.
    pub grams: Weighed,
}

/// A food by its diet answers alone, and why they are: one no USDA food is ("nutritional yeast"), one
/// its label answers for ("vegan butter"), or an ingredient beside one of these in a choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub name: String,
    pub vegan: String,
    pub vegetarian: String,
    /// What to check where an answer is unknown: if it holds, the food is fit.
    pub vegan_if: Option<String>,
    pub vegetarian_if: Option<String>,
    /// What a few makes of it, in some form the line may be of, hold: its answers stand.
    pub on_label: Option<String>,
    pub why: String,
}

/// What a line's name says where it finds no food: the names of foods from animals it is made of
/// (`diet/names.toml`), and the diets each of them rules out.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub names: Vec<String>,
    pub not_vegan: bool,
    pub not_vegetarian: bool,
    /// What to check of each, where they leave vegetarian unknown; none where one rules it out.
    pub vegetarian_if: Vec<String>,
}

/// Something to check, or to look for on a label, and the lines it is of, as a report names them.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub of: Vec<String>,
    /// What must hold, or what a few makes hold, read after the names: "not filtered through bone
    /// char".
    pub holds: String,
}

impl Check {
    /// Puts `of` under what `holds` of it, each once.
    fn add(checks: &mut Vec<Check>, of: String, holds: String) {
        match checks.iter_mut().find(|c| c.holds == holds) {
            Some(c) if c.of.contains(&of) => {}
            Some(c) => c.of.push(of),
            None => checks.push(Check {
                of: vec![of],
                holds,
            }),
        }
    }
}

/// The two diets a recipe is answered for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Diet {
    Vegan,
    Vegetarian,
}

impl Diet {
    fn name(self) -> &'static str {
        self.of("vegan", "vegetarian")
    }

    /// Of a thing said for each diet, this one's.
    fn of<T>(self, vegan: T, vegetarian: T) -> T {
        match self {
            Diet::Vegan => vegan,
            Diet::Vegetarian => vegetarian,
        }
    }
}

/// A recipe's answer for one diet, and the lines, by position, that decided it.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// yes, no or unknown.
    pub answer: &'static str,
    pub lines: Vec<usize>,
    /// The optional lines the answer holds without: with one of them, it would be weaker.
    pub without: Vec<usize>,
    /// Where the answer is unknown, what to check: if all of it holds, and each line of `unanswered`
    /// is fit for the diet, the answer is yes. An optional line's is asked only if it is used.
    pub checks: Vec<Check>,
    /// The lines, as a report names them, that VBCI has nothing to check of.
    pub unanswered: Vec<String>,
}

/// A nutrient's total over a recipe's lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    /// The nutrient's key.
    pub nutrient: String,
    pub name: String,
    pub unit: String,
    pub amount: Range,
    /// How many lines it covers: those with grams whose food has a value for the nutrient.
    pub lines: usize,
}

/// A recipe, analysed.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub title: Option<String>,
    /// Its servings, when its metadata gives a whole number.
    pub servings: Option<u32>,
    pub lines: Vec<Line>,
    pub vegan: Answer,
    pub vegetarian: Answer,
    /// What a few makes of the lines' foods hold, to look for on a label: no answer turns on it.
    pub on_labels: Vec<Check>,
    /// One per nutrient, in the export's order.
    pub totals: Vec<Total>,
}

fn parser() -> CooklangParser {
    CooklangParser::new(Extensions::all(), converter())
}

/// The text of each of cooklang's diagnostics.
fn diagnostics<'a>(of: impl Iterator<Item = &'a cooklang::error::SourceDiag>) -> Vec<String> {
    of.map(|d| d.to_string()).collect()
}

/// How cooklang's messages for a timer whose time it does not read start.
const TIMER_UNREAD: [&str; 3] = [
    "Timer unit is not time: ",
    "Timer value is text: ",
    "Unknown timer unit: ",
];

/// Checks a recipe record: it parses with no error and no warning, and has a title and a whole
/// number of servings, 1 or more.
pub fn check_record(text: &str) -> Result<(), String> {
    let (recipe, warnings) = parser()
        .parse(text)
        .into_result()
        .map_err(|r| diagnostics(r.errors()).join("; "))?;
    let warnings = diagnostics(warnings.warnings());
    if !warnings.is_empty() {
        return Err(format!("cooklang warns: {}", warnings.join("; ")));
    }
    if recipe.metadata.title().is_none_or(|t| t.trim().is_empty()) {
        return Err("no title".into());
    }
    match recipe.metadata.servings() {
        Some(Servings::Number(n)) if n >= 1 => Ok(()),
        other => Err(format!(
            "servings is {other:?}, not a whole number 1 or more"
        )),
    }
}

/// A cell's text; none for null or another type, as for `number` and `integer`.
pub(crate) fn text(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(x) => Some(*x),
        Value::Integer(x) => Some(*x as f64),
        _ => None,
    }
}

pub(crate) fn integer(v: &Value) -> Option<i64> {
    match v {
        Value::Integer(x) => Some(*x),
        _ => None,
    }
}

/// A table of the export and the positions of the fields named.
pub(crate) fn columns<'a, const N: usize>(
    export: &'a Export,
    table: &str,
    names: [&str; N],
) -> Result<(&'a Table, [usize; N]), String> {
    let t = export
        .table(table)
        .ok_or_else(|| format!("the export has no table {table}"))?;
    let mut at = [0; N];
    for (i, n) in names.iter().enumerate() {
        at[i] = t
            .column(n)
            .ok_or_else(|| format!("the export's {table} has no field {n}"))?;
    }
    Ok((t, at))
}

/// A line's name as an alias is written: lowercased, with single spaces.
fn key(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lowercase words of letters and digits, each between single spaces: " cup chopped " for
/// "Cup, chopped". A phrase holds another's words, in order, when its text contains the other's.
fn phrase(s: &str) -> String {
    let words: Vec<String> = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    format!(" {} ", words.join(" "))
}

/// The states `text` names, each once: by its own words, or by one of `STATE_WORDS`.
fn states_in(text: &str) -> Vec<&'static str> {
    let text = phrase(text);
    let says = |words: &str| text.contains(&phrase(words));
    STATES
        .into_iter()
        .filter(|s| {
            says(&s.replace('_', " ")) || STATE_WORDS.iter().any(|(w, of)| of == s && says(w))
        })
        .collect()
}

struct Form {
    ingredient: String,
    state: String,
    is_default: bool,
    fdc_id: i64,
    /// For a canned food USDA weighs drained, the same food with its liquid, where a record says.
    undrained: Option<i64>,
    /// The texts of its food's portions that weigh a line only where the line's words name them.
    if_named: BTreeSet<String>,
    /// The texts of its food's portions that weigh no line of it, as they are of the food ground,
    /// cut or grown to another size.
    not_by: BTreeSet<String>,
}

/// The count unit whose lines are of an ingredient's canned form, where it has one.
const CAN: &str = "can";

/// The count unit that counts whole items, as an amount with no unit does.
const EACH: &str = "each";

/// Which of a line's texts a word is in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Unit,
    Note,
    Name,
}

/// The words beside a line's unit that choose among its food's portions, in order: its note as one
/// run, what the note is read as, and what its name is read past.
fn choosing<'a>(note: &'a str, noted: &'a Name, name: &'a Name) -> Vec<(&'a str, By)> {
    let of = |n: &'a Name, by: By| {
        let words = n.size.as_deref().into_iter().chain(n.words.iter().copied());
        words.map(move |w| (w, by))
    };
    [(note, By::Note)]
        .into_iter()
        .chain(of(noted, By::Note))
        .chain(of(name, By::Name))
        .collect()
}

/// A line's unit, as it is read.
enum Unit {
    /// A mass unit, by the grams in one.
    Mass(f64),
    /// A volume unit, by cooklang's symbol for it and the millilitres in one.
    Volume(String, f64),
    /// A count unit, by its key.
    Count(String),
    /// A pack that gives its weight, by its count unit and the grams it gives.
    Pack(String, f64),
}

/// A line's unit, and what its text says beside the unit's name.
struct LineUnit {
    unit: Unit,
    /// A size before a count unit's name: "large" in "large cloves".
    size: Option<String>,
    /// What follows the unit's name, after a comma or in parentheses: "chopped" in "cup, chopped".
    rest: String,
}

struct Portion {
    fdc_id: i64,
    kind: String,
    unit: String,
    grams_per_unit: f64,
    grams_per_ml: Option<f64>,
    /// Its text: its unit's text, and its modifier where that differs.
    text: String,
}

/// What a line is read against, from the export's tables.
struct Kitchen {
    /// Each alias with its ingredient, and each shared name with every ingredient it may mean.
    aliases: BTreeMap<String, Vec<String>>,
    /// Names that, alone or ending a longer one, are complete beside an "or".
    complete: BTreeSet<String>,
    /// Each ingredient with each word that, in its name, leaves unclear which food it is.
    unclear: BTreeSet<(String, String)>,
    forms: Vec<Form>,
    /// The ingredients that are a food as harvested.
    harvested: BTreeSet<String>,
    foods: BTreeMap<i64, Food>,
    /// Each name of a food from an animal, with whether it rules out vegan, and vegetarian, and
    /// what to check where it leaves vegetarian unknown; and the words that may stand beside one.
    animals: BTreeMap<String, ([bool; 2], Option<String>)>,
    beside: BTreeSet<String>,
    /// Each food no USDA food is, by its own name, which `aliases` gives for each of its names.
    without: BTreeMap<String, Known>,
    /// Each word that, starting the name of a food VBCI does not have, answers for it.
    labels: BTreeMap<String, Known>,
    /// Each food's amount per 100 g of each nutrient it has a value for.
    amounts: BTreeMap<i64, BTreeMap<String, f64>>,
    /// Each nutrient's key, name and unit, in the export's order.
    nutrients: Vec<(String, String, String)>,
    portions: Vec<Portion>,
    /// Each count unit's names, with the unit it names.
    counts: BTreeMap<String, String>,
    /// The count units one of which is one whole item of a food.
    whole: BTreeSet<String>,
    /// The count units that are sizes, and those that are packs whose label gives a weight.
    sizes: BTreeSet<String>,
    packs: BTreeSet<String>,
    /// Each alias or shared name ending in a count unit's name, or starting with a size's, with that
    /// unit.
    alias_units: BTreeMap<String, String>,
    converter: Converter,
}

/// Words that put a second food in a name, or take one out of it.
const JOINS: [&str; 9] = [
    "or",
    "and",
    "with",
    "plus",
    "not",
    "non",
    "if",
    "without",
    "alternatively",
];

impl Known {
    /// A USDA food's answers.
    fn of(food: &Food) -> Known {
        Known {
            name: food.ingredient.clone(),
            vegan: food.vegan.clone(),
            vegetarian: food.vegetarian.clone(),
            vegan_if: food.vegan_if.clone(),
            vegetarian_if: food.vegetarian_if.clone(),
            on_label: food.on_label.clone(),
            why: String::new(),
        }
    }

    /// Puts this among `known`, unless it is there: one alike but for having nothing on a label is
    /// the same, with what the other has.
    fn add_to(self, known: &mut Vec<Known>) {
        let bare = |k: &Known| Known {
            on_label: None,
            ..k.clone()
        };
        let fits = |k: &Known| {
            k.on_label.is_none() || self.on_label.is_none() || k.on_label == self.on_label
        };
        match known.iter_mut().find(|k| fits(k) && bare(k) == bare(&self)) {
            Some(k) => k.on_label = k.on_label.take().or(self.on_label),
            None => known.push(self),
        }
    }
}

impl Kitchen {
    fn new(export: &Export) -> Result<Kitchen, String> {
        let bad =
            |table: &str, n: usize| format!("the export's {table}: row {} lacks a value", n + 1);
        let (t, [alias, ingredient]) =
            columns(export, "ingredient_alias", ["alias", "ingredient"])?;
        let mut aliases = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(a), Some(i)) = (text(&r[alias]), text(&r[ingredient])) else {
                return Err(bad("ingredient_alias", n));
            };
            aliases.insert(a.to_string(), vec![i.to_string()]);
        }
        let (t, [name, position, ingredient]) = columns(
            export,
            "shared_name_ingredient",
            ["name", "position", "ingredient"],
        )?;
        let mut shared: BTreeMap<&str, BTreeMap<i64, String>> = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(name), Some(at), Some(i)) =
                (text(&r[name]), integer(&r[position]), text(&r[ingredient]))
            else {
                return Err(bad("shared_name_ingredient", n));
            };
            shared.entry(name).or_default().insert(at, i.to_string());
        }
        for (name, of) in shared {
            aliases.insert(name.to_string(), of.into_values().collect());
        }
        let (t, [name]) = columns(export, "complete_name", ["name"])?;
        let mut complete = BTreeSet::new();
        for (n, r) in t.rows.iter().enumerate() {
            let name = text(&r[name]).ok_or_else(|| bad("complete_name", n))?;
            complete.insert(name.to_string());
        }
        let (t, [name, vegan, vegetarian, vegetarian_if]) = columns(
            export,
            "diet_name",
            ["name", "vegan", "vegetarian", "vegetarian_if"],
        )?;
        let mut animals = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let Some(name) = text(&r[name]) else {
                return Err(bad("diet_name", n));
            };
            let no = [vegan, vegetarian].map(|at| text(&r[at]) == Some("no"));
            let check = text(&r[vegetarian_if]).map(str::to_string);
            animals.insert(name.to_string(), (no, check));
        }
        let (t, [word]) = columns(export, "diet_name_beside", ["word"])?;
        let mut beside = BTreeSet::new();
        for (n, r) in t.rows.iter().enumerate() {
            let word = text(&r[word]).ok_or_else(|| bad("diet_name_beside", n))?;
            beside.insert(word.to_string());
        }
        let known = |r: &[Value], name: usize, at: [usize; 5]| {
            let cells = at.map(|at| text(&r[at]).map(str::to_string));
            let [vegan, vegan_if, vegetarian, vegetarian_if, why] = cells;
            Some(Known {
                name: text(&r[name])?.to_string(),
                vegan: vegan?,
                vegetarian: vegetarian?,
                vegan_if,
                vegetarian_if,
                on_label: None,
                why: why?,
            })
        };
        const SAID: [&str; 5] = ["vegan", "vegan_if", "vegetarian", "vegetarian_if", "why"];
        let (_, said) = columns(export, "food_without_usda", SAID)?;
        let (t, [name, food]) = columns(export, "food_without_usda", ["name", "food"])?;
        let mut without = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let bad = || bad("food_without_usda", n);
            let name = text(&r[name]).ok_or_else(bad)?;
            let food = known(r, food, said).ok_or_else(bad)?;
            aliases.insert(name.to_string(), vec![food.name.clone()]);
            without.insert(food.name.clone(), food);
        }
        let (_, said) = columns(export, "diet_label", SAID)?;
        let (t, [word]) = columns(export, "diet_label", ["word"])?;
        let mut labels = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let label = known(r, word, said);
            let label = label.ok_or_else(|| bad("diet_label", n))?;
            labels.insert(label.name.clone(), label);
        }
        let (t, [ingredient, word]) =
            columns(export, "ingredient_unclear_if", ["ingredient", "word"])?;
        let mut unclear = BTreeSet::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(i), Some(w)) = (text(&r[ingredient]), text(&r[word])) else {
                return Err(bad("ingredient_unclear_if", n));
            };
            unclear.insert((i.to_string(), w.to_string()));
        }
        let (t, [ingredient, origin]) =
            columns(export, "ingredient_origin", ["ingredient", "origin"])?;
        let harvested = (t.rows.iter())
            .filter(|r| text(&r[origin]) == Some("harvested"))
            .filter_map(|r| text(&r[ingredient]).map(str::to_string))
            .collect();
        let (t, [ingredient, state, is_default, fdc_id, undrained]) = columns(
            export,
            "ingredient_form",
            [
                "ingredient",
                "state",
                "is_default",
                "fdc_id",
                "undrained_fdc_id",
            ],
        )?;
        let (named, [of, in_state, portion]) = columns(
            export,
            "ingredient_form_if_named",
            ["ingredient", "state", "portion"],
        )?;
        let (others, [not_of, not_in, not_portion]) = columns(
            export,
            "ingredient_form_not_by",
            ["ingredient", "state", "portion"],
        )?;
        let mut not_by: BTreeMap<(&str, &str), BTreeSet<String>> = BTreeMap::new();
        for (n, r) in others.rows.iter().enumerate() {
            let (Some(i), Some(s), Some(p)) =
                (text(&r[not_of]), text(&r[not_in]), text(&r[not_portion]))
            else {
                return Err(bad("ingredient_form_not_by", n));
            };
            not_by.entry((i, s)).or_default().insert(p.to_string());
        }
        let mut if_named: BTreeMap<(&str, &str), BTreeSet<String>> = BTreeMap::new();
        for (n, r) in named.rows.iter().enumerate() {
            let (Some(i), Some(s), Some(p)) = (text(&r[of]), text(&r[in_state]), text(&r[portion]))
            else {
                return Err(bad("ingredient_form_if_named", n));
            };
            if_named.entry((i, s)).or_default().insert(p.to_string());
        }
        let mut forms = Vec::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(i), Some(s), Value::Boolean(d), Some(f)) = (
                text(&r[ingredient]),
                text(&r[state]),
                &r[is_default],
                integer(&r[fdc_id]),
            ) else {
                return Err(bad("ingredient_form", n));
            };
            forms.push(Form {
                ingredient: i.to_string(),
                state: s.to_string(),
                is_default: *d,
                fdc_id: f,
                undrained: integer(&r[undrained]),
                if_named: if_named.remove(&(i, s)).unwrap_or_default(),
                not_by: not_by.remove(&(i, s)).unwrap_or_default(),
            });
        }
        let (
            t,
            [
                fdc_id,
                description,
                vegan,
                vegan_basis,
                vegetarian,
                vegetarian_basis,
            ],
        ) = columns(
            export,
            "food_diet",
            [
                "fdc_id",
                "description",
                "vegan",
                "vegan_basis",
                "vegetarian",
                "vegetarian_basis",
            ],
        )?;
        let mut foods = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let cell = |at: usize| text(&r[at]).map(str::to_string);
            let (Some(f), Some(d), Some(v), Some(vb), Some(g), Some(gb)) = (
                integer(&r[fdc_id]),
                cell(description),
                cell(vegan),
                cell(vegan_basis),
                cell(vegetarian),
                cell(vegetarian_basis),
            ) else {
                return Err(bad("food_diet", n));
            };
            foods.insert(
                f,
                Food {
                    ingredient: String::new(),
                    state: String::new(),
                    fdc_id: f,
                    description: d,
                    vegan: v,
                    vegan_basis: vb,
                    vegetarian: g,
                    vegetarian_basis: gb,
                    vegan_if: None,
                    vegetarian_if: None,
                    on_label: None,
                },
            );
        }
        let (t, [fdc_id, vegan_if, vegetarian_if]) = columns(
            export,
            "diet_check",
            ["fdc_id", "vegan_if", "vegetarian_if"],
        )?;
        for (n, r) in t.rows.iter().enumerate() {
            let food = integer(&r[fdc_id]).and_then(|f| foods.get_mut(&f));
            let food = food.ok_or_else(|| bad("diet_check", n))?;
            food.vegan_if = text(&r[vegan_if]).map(str::to_string);
            food.vegetarian_if = text(&r[vegetarian_if]).map(str::to_string);
        }
        let (t, [fdc_id, says]) = columns(export, "diet_note", ["fdc_id", "says"])?;
        for (n, r) in t.rows.iter().enumerate() {
            let food = integer(&r[fdc_id]).and_then(|f| foods.get_mut(&f));
            let (Some(food), Some(says)) = (food, text(&r[says])) else {
                return Err(bad("diet_note", n));
            };
            food.on_label = Some(says.to_string());
        }
        let (t, [fdc_id, nutrient, amount]) =
            columns(export, "food_nutrient", ["fdc_id", "nutrient", "amount"])?;
        let mut amounts: BTreeMap<i64, BTreeMap<String, f64>> = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(f), Some(k), Some(a)) =
                (integer(&r[fdc_id]), text(&r[nutrient]), number(&r[amount]))
            else {
                return Err(bad("food_nutrient", n));
            };
            amounts.entry(f).or_default().insert(k.to_string(), a);
        }
        let (t, [nutrient, position, name, unit]) =
            columns(export, "nutrient", ["nutrient", "position", "name", "unit"])?;
        let mut nutrients = Vec::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(k), Some(p), Some(nm), Some(u)) = (
                text(&r[nutrient]),
                integer(&r[position]),
                text(&r[name]),
                text(&r[unit]),
            ) else {
                return Err(bad("nutrient", n));
            };
            nutrients.push((p, k.to_string(), nm.to_string(), u.to_string()));
        }
        nutrients.sort_by_key(|(p, ..)| *p);
        let nutrients = nutrients
            .into_iter()
            .map(|(_, k, n, u)| (k, n, u))
            .collect();
        let (
            t,
            [
                fdc_id,
                kind,
                unit,
                grams_per_unit,
                grams_per_ml,
                unit_text,
                modifier,
            ],
        ) = columns(
            export,
            "portion",
            [
                "fdc_id",
                "kind",
                "unit",
                "grams_per_unit",
                "grams_per_ml",
                "unit_text",
                "modifier",
            ],
        )?;
        let mut portions = Vec::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(f), Some(k), Some(u), Some(g), Some(ut)) = (
                integer(&r[fdc_id]),
                text(&r[kind]),
                text(&r[unit]),
                number(&r[grams_per_unit]),
                text(&r[unit_text]),
            ) else {
                return Err(bad("portion", n));
            };
            let text = match text(&r[modifier]) {
                Some(m) if m != ut => format!("{ut}, {m}"),
                _ => ut.to_string(),
            };
            portions.push(Portion {
                fdc_id: f,
                kind: k.to_string(),
                unit: u.to_string(),
                grams_per_unit: g,
                grams_per_ml: number(&r[grams_per_ml]),
                text,
            });
        }
        let (t, [name, unit]) = columns(export, "count_unit_name", ["name", "unit"])?;
        let mut counts = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(nm), Some(u)) = (text(&r[name]), text(&r[unit])) else {
                return Err(bad("count_unit_name", n));
            };
            counts.insert(nm.to_string(), u.to_string());
        }
        let (t, [unit, whole, size, pack]) =
            columns(export, "count_unit", ["unit", "whole", "size", "pack"])?;
        let (mut wholes, mut sizes, mut packs) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (n, r) in t.rows.iter().enumerate() {
            let Some(u) = text(&r[unit]) else {
                return Err(bad("count_unit", n));
            };
            for (at, marked) in [(whole, &mut wholes), (size, &mut sizes), (pack, &mut packs)] {
                match &r[at] {
                    Value::Boolean(true) => {
                        marked.insert(u.to_string());
                    }
                    Value::Boolean(false) => {}
                    _ => return Err(bad("count_unit", n)),
                }
            }
        }
        let (t, [alias, unit]) = columns(export, "ingredient_alias_unit", ["alias", "unit"])?;
        let mut alias_units = BTreeMap::new();
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(a), Some(u)) = (text(&r[alias]), text(&r[unit])) else {
                return Err(bad("ingredient_alias_unit", n));
            };
            alias_units.insert(a.to_string(), u.to_string());
        }
        let (t, [name, unit]) = columns(export, "shared_name_unit", ["name", "unit"])?;
        for (n, r) in t.rows.iter().enumerate() {
            let (Some(a), Some(u)) = (text(&r[name]), text(&r[unit])) else {
                return Err(bad("shared_name_unit", n));
            };
            alias_units.insert(a.to_string(), u.to_string());
        }
        Ok(Kitchen {
            aliases,
            complete,
            unclear,
            forms,
            harvested,
            foods,
            animals,
            beside,
            without,
            labels,
            amounts,
            nutrients,
            portions,
            counts,
            whole: wholes,
            sizes,
            packs,
            alias_units,
            converter: converter(),
        })
    }

    /// The unit `name` names, lowercase with single spaces, as the warehouse reads a portion's
    /// (crates/warehouse, src/portions.rs): a mass or volume unit cooklang knows, else a count unit.
    fn named(&self, name: &str) -> Option<Unit> {
        if let Some(u) = self.converter.find_unit(name) {
            return match u.physical_quantity {
                PhysicalQuantity::Mass => Some(Unit::Mass(u.ratio)),
                PhysicalQuantity::Volume => {
                    let symbol = u.symbols.first().or(u.names.first()).map(|s| s.to_string());
                    Some(Unit::Volume(symbol.unwrap_or_default(), u.ratio * 1000.0))
                }
                _ => None,
            };
        }
        self.counts.get(name).cloned().map(Unit::Count)
    }

    /// The grams a pack's label gives: a number and a mass unit, "15-oz", "14.5 ounce" or "400g".
    fn label(&self, text: &str) -> Option<f64> {
        let end = text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len());
        let amount: f64 = text[..end].parse().ok()?;
        let unit = text[end..].trim_matches([' ', '-']);
        match self.named(unit)? {
            Unit::Mass(grams) if amount > 0.0 => Some(amount * grams),
            _ => None,
        }
    }

    /// A line's unit as its text names it: by all of the text; else by its words before a comma or a
    /// parenthesis, a pack's weight before the pack's name or after it ("15-oz can", "can (15 oz)"),
    /// or a size before a count unit's name ("large cloves"). A pack whose text gives a number that
    /// is no weight, or a size, is not read: USDA's portion may be another pack. "15%oz%can" is 15
    /// ounces in a can.
    fn unit(&self, text: &str) -> Option<LineUnit> {
        let name = key(text);
        let read = |unit: Unit, size: Option<&str>, rest: &str| {
            Some(LineUnit {
                unit,
                size: size.map(str::to_string),
                rest: rest.to_string(),
            })
        };
        if let Some(unit) = self.named(&name) {
            return read(unit, None, "");
        }
        let cut = name.find([',', '(']).unwrap_or(name.len());
        let lead = name[..cut].trim();
        let rest = name[cut..].trim_matches([' ', ',', '(', ')']);
        let pack = |unit: &str| self.packs.contains(unit);
        if let Some((measure, sold)) = lead.split_once('%') {
            let sold = self.counts.get(sold).filter(|u| pack(u))?;
            return match self.named(measure)? {
                Unit::Mass(grams) => read(Unit::Pack(sold.clone(), grams), None, rest),
                _ => None,
            };
        }
        match self.named(lead) {
            Some(Unit::Count(u)) if pack(&u) && rest.contains(|c: char| c.is_ascii_digit()) => {
                return read(Unit::Pack(u, self.label(rest)?), None, "");
            }
            Some(unit) => return read(unit, None, rest),
            None => {}
        }
        let (before, last) = lead.rsplit_once(' ')?;
        // "cup packed" and "packed cup" are a cup, packed.
        let first = lead.split_once(' ')?;
        for (unit, words) in [first, (last, before)] {
            let measure = self.named(unit);
            if let Some(measure @ (Unit::Mass(_) | Unit::Volume(..))) = measure
                && rest.is_empty()
                && words.split(' ').all(|w| preparation(w).is_some())
            {
                return read(measure, None, words);
            }
        }
        let unit = self.counts.get(last)?;
        if pack(unit) {
            return read(Unit::Pack(unit.clone(), self.label(before)?), None, rest);
        }
        let size = self.counts.get(before)?;
        if !self.sizes.contains(size) {
            return None;
        }
        read(Unit::Count(unit.clone()), Some(before), rest)
    }

    /// A line's name, read. One that is an alias as written is read whole: "fresh lemon juice".
    /// Else it is an alias after words for its size, its state or how it is prepared, "small onion"
    /// and "frozen chopped spinach", or that leave what it is made of as it is, "toasted almonds"; and
    /// before a comma or a parenthesis with nothing after it but what `end` reads. A comma after such
    /// words alone is no end: "raw, unsalted almonds". Any other word, and the name is not read.
    fn name(&self, name: &str) -> Option<Name> {
        let mut name = key(name);
        while let Some((first, rest)) = name.split_once(',')
            && self.is_beside(first.trim())
        {
            name = key(&format!("{first} {rest}"));
        }
        let mut read = Name::default();
        let cut = match self.aliases.contains_key(&name) {
            true => name.len(),
            false => name.find([',', '(']).unwrap_or(name.len()),
        };
        let mut lead = name[..cut].trim();
        while !self.aliases.contains_key(lead) {
            let past = self.past(&mut read, lead);
            lead = past.or_else(|| beside(&mut read, lead))?;
        }
        read.alias = lead.to_string();
        self.end(read, &name[cut..])
    }

    /// Whether `text` is one or more words a name is read past before its alias, and nothing else.
    fn is_beside(&self, mut text: &str) -> bool {
        let mut read = Name::default();
        let any = !text.is_empty();
        while !text.is_empty() {
            let past = self.past(&mut read, text);
            match past.or_else(|| beside(&mut read, text)) {
                Some(rest) => text = rest,
                None => return false,
            }
        }
        any
    }

    /// `read` with what the end of its name, after a comma or in parentheses, says of the food: as
    /// `said`, past the words of `END_WORDS` and amounts too. After an amount or an "into", a size or
    /// a cut is not the food's own ("cut into large pieces"), and a word of the alias is the food
    /// again ("lemon juice (2 lemons)"). None where it says anything else, gives a percentage, which
    /// may be a kind's ("milk (2%)"), or says drained of what no record has a canned form of.
    fn end(&self, mut read: Name, text: &str) -> Option<Name> {
        if text.contains('%') {
            return None;
        }
        let alias = read.alias.clone();
        let is_own = |word: &str| alias.split(' ').any(|w| singular(w) == singular(word));
        let text = phrase(text);
        let mut text = text.trim();
        let mut of_pieces = false;
        while !text.is_empty() {
            let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
            let ends = END_WORDS.iter().filter_map(|w| Some((*w, after(text, w)?)));
            if let Some((word, rest)) = ends.max_by_key(|(w, _)| w.len()) {
                of_pieces |= word == "into";
                text = rest;
            } else if first == "drained" {
                let in_cans = |i: &String| {
                    let mut forms = self.forms.iter();
                    forms.any(|f| &f.ingredient == i && f.state == "canned")
                };
                read.drained = self.aliases[&read.alias].iter().all(in_cans);
                if !read.drained {
                    return None;
                }
                text = rest;
            } else if is_amount(first) {
                of_pieces = true;
                text = rest;
            } else if matches!(first, "and" | "optional")
                || ADVERBS.contains(&first)
                || of_pieces && (END_UNITS.contains(&first) || is_own(first))
            {
                text = rest;
            } else if first == "boiled" {
                read.beside = read.beside.or(Some("boiled"));
                text = rest;
            } else if of_pieces {
                let mut pieces = Name {
                    state: read.state,
                    ..Name::default()
                };
                text = self.past(&mut pieces, text)?;
                read.state = pieces.state;
            } else {
                text = self.past(&mut read, text)?;
            }
        }
        Some(read)
    }

    /// The names a line's name gives, read: one, or each side of a choice, "parsley or cilantro".
    fn sides(&self, name: &str) -> Result<Vec<Name>, NoGrams> {
        match self.name(name) {
            Some(name) => Ok(vec![name]),
            None => self.choice(name),
        }
    }

    /// Each side of a name that gives a choice, before an "or", or a comma before one: "honey,
    /// molasses, or maple syrup". The end of the last side finishes one before it where that is a
    /// name: "lemon or lime juice" is two juices. Else each side is a name alone, and none may be cut
    /// short beside another (`cut_short`). A word for its size, its state or how it is prepared is of
    /// the sides after it too, up to one with its own; those after the last side are of all.
    fn choice(&self, name: &str) -> Result<Vec<Name>, NoGrams> {
        let none = || NoGrams::NoIngredient;
        let mut text = key(name);
        // "peanut oil (or vegetable oil)".
        if let Some((before, rest)) = text.split_once(" (or ")
            && let Some((side, after)) = rest.split_once(')')
        {
            text = format!("{before} or {side}{after}");
        }
        let (before, last) = text.rsplit_once(" or ").ok_or_else(none)?;
        let (last, end) = last.split_at(last.find([',', '(']).unwrap_or(last.len()));
        let last = last.trim();
        let mut sides = Vec::new();
        let before = before.split(" or ").flat_map(|side| side.split(','));
        for side in before.map(str::trim).filter(|s| !s.is_empty()) {
            let ends = last.match_indices(' ').map(|(at, _)| &last[at..]);
            let finished = ends.map(|end| format!("{side}{end}"));
            let mut finished = finished.filter(|name| name != last);
            let read = finished.find_map(|name| self.name(&name));
            sides.push(read.or_else(|| self.name(side)).ok_or_else(none)?);
        }
        sides.push(self.name(last).ok_or_else(none)?);
        for (n, side) in sides.iter().enumerate() {
            let mut others = sides.iter().enumerate().filter(|(m, _)| *m != n);
            if others.any(|(m, other)| self.cut_short(&side.alias, &other.alias, m < n)) {
                return Err(NoGrams::Short(side.alias.clone()));
            }
        }
        for n in 1..sides.len() {
            let (before, side) = sides.split_at_mut(n);
            let (before, side) = (&before[n - 1], &mut side[0]);
            side.state = side.state.or(before.state);
            side.size = side.size.take().or_else(|| before.size.clone());
            if side.words.is_empty() {
                side.words = before.words.clone();
            }
            side.beside = side.beside.or(before.beside);
        }
        let said = sides.into_iter().map(|side| self.end(side, end));
        said.collect::<Option<_>>().ok_or_else(none)
    }

    /// Whether `name`, a side of a choice, may be cut short beside `other`, a longer one: its end left
    /// to the other's, as "walnut" in "walnut or almond butter" and "lime" in "lemon juice or lime"; or,
    /// after it, its start, as "cream" in "coconut milk or cream". It may where the two do make another
    /// food's name, and else unless it ends as the other does, starts it ("egg or egg white"), is a
    /// plural or ends in a name of `complete`.
    fn cut_short(&self, name: &str, other: &str, is_after: bool) -> bool {
        let last = |s: &str| {
            let last = s.rsplit(' ').next().unwrap_or_default();
            last.strip_suffix('s').unwrap_or(last).to_string()
        };
        if !other.contains(' ') || last(name) == last(other) || after(other, name).is_some() {
            return false;
        }
        let another = |made: String| {
            let of = self.aliases.get(&made);
            of.is_some_and(|of| Some(of) != self.aliases.get(name))
        };
        let mut spaces = other.match_indices(' ').map(|(at, _)| at);
        let made = spaces.any(|at| {
            let (start, end) = other.split_at(at);
            another(format!("{name}{end}")) || is_after && another(format!("{start} {name}"))
        });
        let complete = (self.complete.iter()).any(|c| {
            name.strip_suffix(c.as_str())
                .is_some_and(|s| s.is_empty() || s.ends_with(' '))
        });
        let plural = name.ends_with('s') && !name.ends_with("ss");
        made || !(complete || plural)
    }

    /// `read` with what `text`, a name's end or a note, says of the food; none where it says
    /// anything but its size, its state, how it is prepared, "and" and "optional".
    fn said(&self, mut read: Name, text: &str) -> Option<Name> {
        let text = phrase(text);
        let mut text = text.trim();
        while !text.is_empty() {
            let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
            text = match first {
                "and" | "optional" => rest,
                _ => self.past(&mut read, text)?,
            };
        }
        Some(read)
    }

    /// The rest of `text` after the size, the state or the word for how a food is prepared that it
    /// starts with, which `read` keeps. None where it starts with another word, or with a second
    /// size or state.
    fn past<'a>(&self, read: &mut Name, text: &'a str) -> Option<&'a str> {
        let warm = text.strip_prefix("at ").unwrap_or(text);
        if let Some(rest) = after(warm, "room temperature") {
            return Some(rest);
        }
        let sizes = self.counts.iter().filter(|(_, u)| self.sizes.contains(*u));
        let size = sizes.filter_map(|(name, _)| Some((name, after(text, name)?)));
        if let Some((name, rest)) = size.max_by_key(|(name, _)| name.len()) {
            let same = read.size.as_ref().is_none_or(|s| s == name);
            read.size = Some(name.clone());
            return same.then_some(rest);
        }
        let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
        if let Some(state) = state_of(first) {
            let same = read.state.is_none_or(|s| s == state);
            read.state = Some(state);
            return same.then_some(rest);
        }
        if ADVERBS.contains(&first) {
            let next = rest.split(' ').next()?;
            let read = preparation(next).is_some() || SAME_DIET_WORDS.contains(&next);
            return read.then_some(rest);
        }
        read.words.push(preparation(first)?);
        Some(rest)
    }

    /// What a name that finds no food says, where it is names of foods from animals beside nothing but
    /// words that leave them those foods: "boneless chicken thighs". None where another word stands
    /// beside them ("chicken of the woods"), or one side of an "or" has no such name ("milk or
    /// water"). A diet is ruled out where each of the names rules it out: "duck eggs" are eggs.
    fn told(&self, name: &str) -> Option<Told> {
        let text = key(&name.replace(['(', ')', ',', ';', ':'], " "));
        let mut text = text.as_str();
        let mut told = Told {
            names: Vec::new(),
            not_vegan: true,
            not_vegetarian: true,
            vegetarian_if: Vec::new(),
        };
        let mut checks = Vec::new();
        let mut said = false;
        while !text.is_empty() {
            let names = self.animals.iter();
            let named = names.filter_map(|(name, said)| Some((name, said, after(text, name)?)));
            let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
            if let Some((name, (no, check), rest)) = named.max_by_key(|(name, _, _)| name.len()) {
                told.names.push(name.clone());
                told.not_vegan &= no[0];
                told.not_vegetarian &= no[1];
                checks.push(check.clone());
                said = true;
                text = rest;
            } else if first == "or" {
                if !said {
                    return None;
                }
                said = false;
                text = rest;
            } else if self.beside.contains(first) {
                text = rest;
            } else {
                let past = self.past(&mut Name::default(), text);
                text = past.or_else(|| beside(&mut Name::default(), text))?;
            }
        }
        let checks: Option<Vec<String>> = checks.into_iter().collect();
        told.vegetarian_if = checks.unwrap_or_default();
        (said && (told.not_vegan || told.not_vegetarian)).then_some(told)
    }

    /// Each food a line may be, by its diet answers alone, where one is a food no USDA food is, or the
    /// line leaves open which of its ingredient's foods it is: the one it is, or each of a choice
    /// where every side finds one. Else none.
    fn known(&self, sides: &[Name], note: &str, unit: Option<&LineUnit>) -> Vec<Known> {
        let mut known: Vec<Known> = Vec::new();
        let mut unlisted = false;
        for side in sides {
            let of = match self.foods(side, note, unit) {
                Err(NoGrams::NoUsda(food)) => {
                    unlisted = true;
                    vec![self.without[&food].clone()]
                }
                Ok(foods) => foods.iter().map(Known::of).collect(),
                Err(why) => match self.any_form(side, &why) {
                    Some(any) => {
                        unlisted = true;
                        any
                    }
                    None => return Vec::new(),
                },
            };
            for one in of {
                one.add_to(&mut known);
            }
        }
        known.retain(|_| unlisted);
        known
    }

    /// The diet answers of the forms a name may be of, each once, where its words leave open which it
    /// is, or give one its ingredient's record lacks, and add nothing to the food: a word of
    /// `SAME_DIET_WORDS`, or, where each ingredient is a food as harvested, any that `foods` finds
    /// unclear and a state of `PLAIN_STATES`. A made food may be another in another state: fresh
    /// pasta is often of egg. They are the forms in the state the name gives, else, of a plain state,
    /// those in one, else all.
    fn any_form(&self, name: &Name, why: &NoGrams) -> Option<Vec<Known>> {
        let of = self.aliases.get(&name.alias)?;
        let harvested = of.iter().all(|i| self.harvested.contains(i));
        let is_plain = |state: &str| PLAIN_STATES.contains(&state);
        let forms = |i: &String, fits: &dyn Fn(&str) -> bool| -> Vec<&Form> {
            let all = self.forms.iter().filter(|f| &f.ingredient == i);
            all.filter(|f| fits(&f.state)).collect()
        };
        let plain = match why {
            NoGrams::Unclear(word) if harvested || SAME_DIET_WORDS.contains(&word.as_str()) => {
                false
            }
            NoGrams::NoForm(state) if harvested && is_plain(state) => true,
            NoGrams::States(states) if harvested && states.iter().all(|s| is_plain(s)) => true,
            _ => return None,
        };
        let mut any: Vec<Known> = Vec::new();
        for i in of {
            let named = forms(i, &|state| Some(state) == name.state);
            let plain = forms(i, &|state| plain && is_plain(state));
            let mut either = [named, plain, forms(i, &|_| true)].into_iter();
            for form in either.find(|forms| !forms.is_empty())? {
                let known = Known {
                    name: i.clone(),
                    ..Known::of(self.foods.get(&form.fdc_id)?)
                };
                known.add_to(&mut any);
            }
        }
        Some(any)
    }

    /// What the label a name starts with says of it, "vegan butter", where the rest is of one food:
    /// no word of `JOINS`, nor a sign for one, is in it, but after a comma or in parentheses with
    /// nothing but the words any name is read past.
    fn labelled(&self, name: &str) -> Option<Known> {
        let name = key(name);
        let (word, food) = name.split_once(' ')?;
        let label = self.labels.get(word)?;
        let (lead, end) = food.split_at(food.find([',', '(']).unwrap_or(food.len()));
        let one = |text: &str| {
            let mut words = text.split(|c: char| !c.is_alphanumeric());
            !text.contains([',', '/', '&', '+', ';']) && !words.any(|w| JOINS.contains(&w))
        };
        let is_one = !lead.trim().is_empty()
            && one(lead)
            && (one(end) || self.said(Name::default(), end).is_some());
        is_one.then(|| Known {
            name,
            ..label.clone()
        })
    }

    /// The food a line's name and note find, or each it may be where its name is of several
    /// ingredients, or why there is none: each must be found. Of several, a word for a cut leaves out
    /// those dry by default, as only a fresh one is cut: "grated ginger" is the root.
    fn foods(
        &self,
        name: &Name,
        note: &str,
        unit: Option<&LineUnit>,
    ) -> Result<Vec<Food>, NoGrams> {
        let all = &self.aliases[&name.alias];
        if let Some(food) = all.iter().find(|of| self.without.contains_key(*of)) {
            return Err(NoGrams::NoUsda(food.clone()));
        }
        if let Some(word) = name.beside {
            return Err(NoGrams::Unclear(word.to_string()));
        }
        let cut = name.words.iter().any(|w| CUT_WORDS.contains(w));
        let dry = |i: &String| {
            let mut forms = self.forms.iter();
            forms.any(|f| &f.ingredient == i && f.is_default && f.state == "dry")
        };
        let fresh: Vec<&String> = all.iter().filter(|i| !(cut && dry(i))).collect();
        let of = match fresh.is_empty() {
            true => all.iter().collect(),
            false => fresh,
        };
        of.into_iter()
            .map(|i| self.food(i, name, note, unit))
            .collect()
    }

    /// The form of an ingredient a line's name and note find, or why there is none. A state its name
    /// gives comes before its note's. A line in cans that names no state is of the canned form,
    /// where the ingredient has one; one drained is of no other form than its name gives, where it has
    /// a canned one.
    fn food(
        &self,
        ingredient: &String,
        name: &Name,
        note: &str,
        unit: Option<&LineUnit>,
    ) -> Result<Food, NoGrams> {
        let named = name.state.map_or_else(|| states_in(note), |s| vec![s]);
        let in_state = |state: &str| {
            self.forms
                .iter()
                .find(|f| &f.ingredient == ingredient && f.state == state)
        };
        let in_cans =
            unit.is_some_and(|u| matches!(&u.unit, Unit::Count(c) | Unit::Pack(c, _) if c == CAN));
        // A word in the name that leaves the food unclear does so for the ingredient's forms, where
        // it has several, until the line gives one; an ingredient of one form, for another food.
        let given = !named.is_empty() || (in_cans && in_state("canned").is_some());
        let mut forms = self.forms.iter().filter(|f| &f.ingredient == ingredient);
        let several = forms.clone().count() > 1;
        let dry = forms.any(|f| f.is_default && f.state == "dry");
        let unclear = name.words.iter().find(|w| {
            let listed = (ingredient.clone(), w.to_string());
            (self.unclear.contains(&listed) && !(given && several))
                || (dry && CUT_WORDS.contains(w) && !given)
        });
        if let Some(word) = unclear {
            return Err(NoGrams::Unclear(word.to_string()));
        }
        let drained = name.drained || says_drained(note);
        if drained
            && named.is_empty()
            && !in_cans
            && in_state("canned").is_some_and(|f| !f.is_default)
        {
            return Err(NoGrams::Unclear("drained".into()));
        }
        let form = match named[..] {
            [] => in_cans.then(|| in_state("canned")).flatten().or_else(|| {
                self.forms
                    .iter()
                    .find(|f| &f.ingredient == ingredient && f.is_default)
            }),
            [state] => in_state(state),
            _ => {
                return Err(NoGrams::States(
                    named.iter().map(|s| s.to_string()).collect(),
                ));
            }
        };
        let form = form.ok_or_else(|| NoGrams::NoForm(named.concat()))?;
        let food = self
            .foods
            .get(&form.fdc_id)
            .ok_or_else(|| NoGrams::NoForm(form.state.clone()))?;
        Ok(Food {
            ingredient: ingredient.clone(),
            state: form.state.clone(),
            ..food.clone()
        })
    }

    /// Whether a portion's text has `words` as one run, in their order. A size's name is a portion's
    /// own size: "large" is not in "extra large".
    fn says(&self, p: &Portion, words: &str) -> bool {
        let size = self.counts.get(&key(words));
        if let Some(size) = size.filter(|u| self.sizes.contains(*u))
            && self.sizes.contains(&p.unit)
        {
            return *size == p.unit;
        }
        let words = phrase(words);
        !words.trim().is_empty() && phrase(&p.text).contains(&words)
    }

    /// The grams an amount of whole items of `food` gives, or of the unit the line's name has, and
    /// how. A size in the line's name or note is the item's: no other size's portion weighs it.
    fn bare(&self, food: &Food, amount: Range, note: &str, noted: &Name, name: &Name) -> Weighed {
        let choosers = choosing(note, noted, name);
        let words: Vec<&str> = choosers.iter().map(|(w, _)| *w).collect();
        let size = name.size.as_deref().or(noted.size.as_deref());
        if let Some(named) = self.alias_units.get(&name.alias) {
            let (per, texts, by) = self
                .portions(food, "count", |u| u == named, &words)
                .ok_or_else(|| NoGrams::NoNamedPortion(named.clone()))?;
            let by = by.map(|n| choosers[n]);
            let how = match by {
                Some((_, By::Name)) => How::PortionsByName(texts),
                Some(_) => How::PortionsByNote(texts),
                None => How::Portions(texts),
            };
            let how = match size {
                Some(size) if by.is_none_or(|(w, _)| w != size) => {
                    How::Unsized(size.to_string(), Box::new(how))
                }
                _ => how,
            };
            return Ok((amount.times(per), How::Named(named.clone(), Box::new(how))));
        }
        let whole = |u: &str| self.whole.contains(u);
        let (per, texts, by) = self
            .portions(food, "count", whole, &words)
            .ok_or_else(|| self.unweighed(food, "count", whole, None, NoGrams::NoWhole))?;
        if let Some(size) = size {
            let mut sized = self.weighing(food, "count", &words);
            sized.retain(|p| whole(&p.unit) && self.says(p, size));
            if sized.is_empty() {
                return Err(NoGrams::NoPortion(size.to_string()));
            }
            let per = Range::of(&sized.iter().map(|p| p.grams_per_unit).collect::<Vec<_>>());
            let texts = sized.iter().map(|p| p.text.clone()).collect();
            let how = match name.size {
                Some(_) => How::WholeByName(texts),
                None => How::WholeByNote(texts),
            };
            return Ok((amount.times(per), how));
        }
        let how = match by.map(|n| choosers[n].1) {
            Some(By::Name) => How::WholeByName(texts),
            Some(_) => How::WholeByNote(texts),
            None => How::Whole(texts),
        };
        Ok((amount.times(per), how))
    }

    /// The foods a line's sides are, each once, and its grams. Of a side, over those its name may mean
    /// (`over`); of several, over them all, and none where one side has none: a cook may use it.
    fn grams_of(
        &self,
        sides: &[(Name, Vec<Food>)],
        quantity: Option<&Quantity>,
        unit: Option<&LineUnit>,
        note: &str,
    ) -> (Vec<Food>, Weighed) {
        let (mut foods, mut each) = (Vec::new(), Vec::new());
        let mut of_sides = Vec::new();
        for (name, may_be) in sides {
            let own = may_be
                .iter()
                .map(|f| self.grams(f, quantity, unit, note, name));
            let own: Vec<Weighed> = own.collect();
            of_sides.push(over(may_be, own.clone()));
            for one in may_be.iter().cloned().zip(own) {
                if !foods
                    .iter()
                    .cloned()
                    .zip(each.iter().cloned())
                    .any(|had| had == one)
                {
                    foods.push(one.0);
                    each.push(one.1);
                }
            }
        }
        let mut without = sides.iter().zip(&of_sides);
        let grams = match without.find_map(|((name, _), g)| Some((name, g.as_ref().err()?))) {
            Some((_, why)) if of_sides.iter().all(|g| g.as_ref().err() == Some(why)) => {
                Err(why.clone())
            }
            Some((name, why)) => Err(NoGrams::Side(name.alias.clone(), Box::new(why.clone()))),
            None => over(&foods, each),
        };
        (foods, grams)
    }

    /// The grams of `food` a line's quantity gives, and how, or why it gives none. `name` is the
    /// line's name, which found the food, and `unit` its unit, where one is read. Words narrow the
    /// food's portions in this order: its unit's, its note's, its name's.
    fn grams(
        &self,
        food: &Food,
        quantity: Option<&Quantity>,
        unit: Option<&LineUnit>,
        note: &str,
        name: &Name,
    ) -> Weighed {
        let q = quantity.ok_or(NoGrams::NoAmount)?;
        let amount = match q.value() {
            Amount::Number(n) => Range::one(n.value()),
            Amount::Range { start, end } => Range {
                low: start.value(),
                high: end.value(),
            },
            Amount::Text(t) => amount_in(t).ok_or_else(|| NoGrams::TextAmount(t.clone()))?,
        };
        let noted = self.said(Name::default(), note).unwrap_or_default();
        let unit = match q.unit() {
            Some(text) => Some((text, unit.ok_or_else(|| NoGrams::Unit(text.to_string()))?)),
            None => None,
        };
        let each = |u: &LineUnit| {
            matches!(&u.unit, Unit::Count(c) if c == EACH)
                && self.portions(food, "count", |u| u == EACH, &[]).is_none()
        };
        let Some((text, unit)) = unit.filter(|(_, u)| !each(u)) else {
            return self.bare(food, amount, note, &noted, name);
        };
        // What the unit's own text says beside the unit's name comes before the note.
        let size = unit.size.as_deref().unwrap_or_default();
        let mut choosers = vec![(size, By::Unit), (unit.rest.as_str(), By::Unit)];
        choosers.extend(choosing(note, &noted, name));
        let words: Vec<&str> = choosers.iter().map(|(w, _)| *w).collect();
        // A size in the name or the note is of the unit counted: "small cauliflower", 1 head.
        let counted = matches!(&unit.unit, Unit::Count(c) if !self.sizes.contains(c));
        let sized = [&unit.size, &noted.size, &name.size]
            .into_iter()
            .take(if counted { 3 } else { 1 })
            .find_map(|s| s.as_deref());
        let in_unit = |texts: Vec<String>, by: Option<usize>| {
            let by = by.map(|n| choosers[n]);
            let how = match by {
                Some((_, By::Unit)) => How::PortionsByUnit(texts),
                Some((_, By::Note)) => How::PortionsByNote(texts),
                Some((_, By::Name)) => How::PortionsByName(texts),
                None => How::Portions(texts),
            };
            match sized {
                Some(size) if by.is_none_or(|(w, _)| w != size) => {
                    How::Unsized(size.to_string(), Box::new(how))
                }
                _ => how,
            }
        };
        match &unit.unit {
            Unit::Mass(grams) => Ok((amount.times(Range::one(*grams)), How::Mass)),
            Unit::Volume(symbol, ml) => {
                if let Some((per, texts, by)) =
                    self.portions(food, "volume", |u| u == symbol, &words)
                {
                    return Ok((amount.times(per), in_unit(texts, by)));
                }
                let volume = self.weighing(food, "volume", &words);
                let per_ml: Vec<f64> = volume.iter().filter_map(|p| p.grams_per_ml).collect();
                if per_ml.is_empty() {
                    let none = NoGrams::NoPortion(text.to_string());
                    return Err(self.unweighed(food, "volume", |_| true, Some(text), none));
                }
                Ok((
                    amount.times(Range::one(*ml)).times(Range::of(&per_ml)),
                    How::Density(volume.iter().map(|p| p.text.clone()).collect()),
                ))
            }
            Unit::Count(count) => {
                let (per, texts, by) = self
                    .portions(food, "count", |u| u == count, &words)
                    .ok_or_else(|| {
                        let none = NoGrams::NoPortion(text.to_string());
                        self.unweighed(food, "count", |u| u == count, Some(text), none)
                    })?;
                Ok((amount.times(per), in_unit(texts, by)))
            }
            Unit::Pack(pack, grams) => {
                let (share, how) = self.packed(food, pack, text)?;
                Ok((amount.times(Range::one(grams * share)), how))
            }
        }
    }

    /// The share of a pack's stated weight that is `food`, and how it is reached, or why there is
    /// none: all of it, for a food sold in the pack; for one USDA weighs drained, its can's grams
    /// over those of the same can with its liquid, where the form's record names that food.
    fn packed(&self, food: &Food, pack: &str, text: &str) -> Result<(f64, How), NoGrams> {
        let sold = match pack {
            CAN => food.state == "canned" || food.state == "as_sold",
            _ => food.state != "cooked",
        };
        if !sold {
            return Err(NoGrams::NoPortion(text.to_string()));
        }
        if !phrase(&food.description).contains(" drained ") {
            return Ok((1.0, How::Pack(pack.to_string())));
        }
        let can = |fdc_id: i64| {
            let mut cans = self
                .portions
                .iter()
                .filter(|p| p.fdc_id == fdc_id && p.kind == "count" && p.unit == CAN);
            match (cans.next(), cans.next()) {
                (Some(p), None) => Some(p.grams_per_unit),
                _ => None,
            }
        };
        let undrained = self
            .forms
            .iter()
            .find(|f| f.ingredient == food.ingredient && f.state == food.state)
            .and_then(|f| f.undrained);
        match (can(food.fdc_id), undrained.and_then(can)) {
            (Some(drained), Some(whole)) => Ok((
                drained / whole,
                How::PackDrained(pack.to_string(), drained, whole),
            )),
            _ => Err(NoGrams::Drained(text.to_string())),
        }
    }

    /// Why a line of the food has no grams where no portion of `kind` in a unit `unit` takes weighs
    /// it: that its form leaves one out, else `none`.
    fn unweighed(
        &self,
        food: &Food,
        kind: &str,
        unit: impl Fn(&str) -> bool,
        text: Option<&str>,
        none: NoGrams,
    ) -> NoGrams {
        let left_out = self.portions.iter().any(|p| {
            p.fdc_id == food.fdc_id
                && p.kind == kind
                && unit(&p.unit)
                && self.forms.iter().any(|f| {
                    f.ingredient == food.ingredient
                        && f.state == food.state
                        && f.not_by.contains(&p.text)
                })
        });
        match left_out {
            true => NoGrams::OtherShape(text.map(str::to_string)),
            false => none,
        }
    }
    /// The USDA portions of `kind` that weigh a line of `food`: all it has, less those its form
    /// weighs by only where a line names them and none of `words`, as one run in their order, is in
    /// the portion's text.
    fn weighing(&self, food: &Food, kind: &str, words: &[&str]) -> Vec<&Portion> {
        let form = self
            .forms
            .iter()
            .find(|f| f.ingredient == food.ingredient && f.state == food.state);
        let words: Vec<String> = words.iter().map(|w| phrase(w)).collect();
        let named = |text: &str| {
            let text = phrase(text);
            words
                .iter()
                .any(|w| !w.trim().is_empty() && text.contains(w))
        };
        self.portions
            .iter()
            .filter(|p| p.fdc_id == food.fdc_id && p.kind == kind)
            .filter(|p| !form.is_some_and(|f| f.not_by.contains(&p.text)))
            .filter(|p| !form.is_some_and(|f| f.if_named.contains(&p.text)) || named(&p.text))
            .collect()
    }

    /// Grams in one unit of `food` by the portions of `kind` that weigh it in the units `unit` accepts:
    /// the range of what they give, or, when they disagree, of those whose text holds the words of
    /// the first of `words` to choose among them, as one run in their order: some texts hold them
    /// and some do not. With those portions' texts, and which of `words` chose them. None when it
    /// has no such portion.
    fn portions(
        &self,
        food: &Food,
        kind: &str,
        unit: impl Fn(&str) -> bool,
        words: &[&str],
    ) -> Option<(Range, Vec<String>, Option<usize>)> {
        let mut all = self.weighing(food, kind, words);
        all.retain(|p| unit(&p.unit));
        if all.is_empty() {
            return None;
        }
        let per =
            |ps: &[&Portion]| Range::of(&ps.iter().map(|p| p.grams_per_unit).collect::<Vec<_>>());
        let texts = |ps: &[&Portion]| ps.iter().map(|p| p.text.clone()).collect::<Vec<_>>();
        let range = per(&all);
        for (n, words) in words.iter().enumerate() {
            if range.low == range.high || phrase(words).trim().is_empty() {
                continue;
            }
            let named: Vec<&Portion> = all
                .iter()
                .copied()
                .filter(|p| self.says(p, words))
                .collect();
            if !named.is_empty() && named.len() < all.len() {
                return Some((per(&named), texts(&named), Some(n)));
            }
        }
        Some((range, texts(&all), None))
    }
}

/// The grams over the foods a line's name may mean, from what `each` has. Where they have the same, by
/// a mass say, those; else the range over those USDA has a portion for the line of, which another
/// having none does not widen: nobody counts ground ginger in slices. One that has none for another
/// reason, as whole cloves have no teaspoon of ground ones, leaves the line none.
fn over(foods: &[Food], each: Vec<Weighed>) -> Weighed {
    let first = each.first().cloned();
    let first = first.unwrap_or(Err(NoGrams::NoIngredient));
    if each.iter().all(|g| *g == first) {
        return first;
    }
    let no_portion = |e: &NoGrams| {
        matches!(
            e,
            NoGrams::NoPortion(_) | NoGrams::NoWhole | NoGrams::NoNamedPortion(_)
        )
    };
    let mut why = each.iter().filter_map(|g| g.as_ref().err());
    if let Some(e) = why.find(|e| !no_portion(e)) {
        return Err(e.clone());
    }
    let ranges = each.iter().filter_map(|g| g.as_ref().ok().map(|(r, _)| *r));
    match ranges.reduce(Range::over) {
        Some(range) => {
            let names = foods.iter().map(|f| f.ingredient.clone());
            Ok((range, How::AnyOf(names.zip(each).collect())))
        }
        None => first,
    }
}

/// The weakest of the answers of the lines a recipe is not made without: no if one is, else unknown
/// if one is, else yes; with the lines that decided it, the optional ones that would weaken it, and
/// what to check where it is unknown. A line that may be one of several foods is what they all are,
/// else unknown, whether or not USDA has them; one with no food is no where its name rules the diet
/// out, else unknown. Where every line is optional each decides, and a recipe with no line is
/// unknown.
fn weakest(lines: &[Line], diet: Diet) -> Answer {
    const WEAKEST: [&str; 3] = ["no", "unknown", "yes"];
    let food = |f: &Food| {
        WEAKEST
            .iter()
            .position(|w| w == diet.of(&f.vegan, &f.vegetarian))
    };
    let known = |k: &Known| {
        WEAKEST
            .iter()
            .position(|w| w == diet.of(&k.vegan, &k.vegetarian))
    };
    let answers: Vec<usize> = lines
        .iter()
        .map(|l| match (&l.foods[..], &l.told) {
            ([f, others @ ..], _) if others.iter().all(|o| food(o) == food(f)) => food(f),
            ([], Some(t)) if diet.of(t.not_vegan, t.not_vegetarian) => Some(0),
            _ => match &l.known[..] {
                [k, others @ ..] if others.iter().all(|o| known(o) == known(k)) => known(k),
                _ => None,
            },
        })
        .map(|a| a.unwrap_or(1))
        .collect();
    let every = lines.iter().all(|l| l.optional);
    let decides = |i: &usize| every || !lines[*i].optional;
    let all = 0..lines.len();
    let weakest = all.clone().filter(decides).map(|i| answers[i]).min();
    let at = weakest.unwrap_or(1);
    let (mut checks, mut unanswered): (Vec<Check>, Vec<String>) = (Vec::new(), Vec::new());
    for i in all.clone().filter(|i| at == 1 && answers[*i] == 1) {
        let name = &lines[i].name;
        let name = match decides(&i) {
            true => name.clone(),
            false => format!("{name}, if used"),
        };
        let Some(of) = lines[i].checks(diet) else {
            if !unanswered.contains(&name) {
                unanswered.push(name);
            }
            continue;
        };
        for (food, holds) in of {
            let of = match food {
                Some(food) => format!("{name}, if {food}"),
                None => name.clone(),
            };
            Check::add(&mut checks, of, holds);
        }
    }
    Answer {
        answer: WEAKEST[at],
        lines: all
            .clone()
            .filter(|i| decides(i) && answers[*i] == at)
            .collect(),
        without: all.filter(|i| !decides(i) && answers[*i] < at).collect(),
        checks,
        unanswered,
    }
}

/// What a few makes of the lines' foods hold, each once with every line it is of: with the food,
/// where the line may be another too, and only if it is used, where the line is optional.
fn on_labels(lines: &[Line]) -> Vec<Check> {
    let mut found = Vec::new();
    for l in lines {
        let mut each: Vec<(&str, &Option<String>)> = Vec::new();
        each.extend(l.foods.iter().map(|f| (f.ingredient.as_str(), &f.on_label)));
        if each.is_empty() {
            each.extend(l.known.iter().map(|k| (k.name.as_str(), &k.on_label)));
        }
        let one = each.iter().all(|(_, says)| *says == each[0].1);
        for (food, says) in &each {
            let Some(says) = says else {
                continue;
            };
            let mut of = l.name.clone();
            if !one {
                of.push_str(&format!(", if {}", food.replace('-', " ")));
            }
            if l.optional {
                of.push_str(", if used");
            }
            Check::add(&mut found, of, says.clone());
        }
    }
    found
}

/// Whether a line's text says it is optional: "Parmesan (optional)", and not "not optional".
fn says_optional(text: &str) -> bool {
    let text = phrase(text);
    text.contains(" optional ") && !text.contains(" not optional ")
}

/// Analyses a recipe's text against the export: every ingredient line, and each reference to an
/// earlier one that gives an amount of its own. Err when cooklang refuses the text, but for a timer
/// it does not read, such as one of 2 weeks: that says nothing of the food. A timer in a unit a
/// food's amount is given in is refused still, as it may be a food's ("~{1/4%cup} more honey").
pub fn analyze(text: &str, export: &Export) -> Result<Report, String> {
    let kitchen = Kitchen::new(export)?;
    let (recipe, said) = parser().parse(text).into_tuple();
    let unread = |e: &SourceDiag| TIMER_UNREAD.iter().any(|t| e.message.starts_with(t));
    let of_food = |t: &Timer| {
        let unit = t.quantity.as_ref().and_then(|q| q.unit());
        unit.is_some_and(|u| kitchen.unit(u).is_some())
    };
    let recipe = recipe
        .filter(|r| said.errors().all(unread) && !r.timers.iter().any(of_food))
        .ok_or_else(|| diagnostics(said.errors()).join("; "))?;
    let mut lines = Vec::new();
    for ing in &recipe.ingredients {
        if !ing.relation.is_definition() && ing.quantity.is_none() {
            continue;
        }
        // A reference is its definition's food, so it reads the definition's note, and whether the
        // definition is in cans.
        let defined = match ing.relation.references_to() {
            Some((at, IngredientReferenceTarget::Ingredient)) => &recipe.ingredients[at],
            _ => ing,
        };
        let note = defined.note.clone().unwrap_or_default();
        let unit_of = |q: Option<&Quantity>| q.and_then(|q| q.unit()).and_then(|u| kitchen.unit(u));
        let defined_unit = unit_of(defined.quantity.as_ref());
        let sides = kitchen.sides(&ing.name);
        let known = match &sides {
            Ok(names) => kitchen.known(names, &note, defined_unit.as_ref()),
            Err(_) => kitchen.labelled(&ing.name).into_iter().collect(),
        };
        let found = sides.and_then(|names| {
            let several = names.len() > 1;
            let foods_of = |name: Name| match kitchen.foods(&name, &note, defined_unit.as_ref()) {
                Ok(foods) => Ok((name, foods)),
                Err(why) if several => Err(NoGrams::Side(name.alias, Box::new(why))),
                Err(why) => Err(why),
            };
            names
                .into_iter()
                .map(foods_of)
                .collect::<Result<Vec<_>, _>>()
        });
        let (foods, grams) = match found {
            Ok(sides) => {
                let q = ing.quantity.as_ref();
                kitchen.grams_of(&sides, q, unit_of(q).as_ref(), &note)
            }
            Err(why) => (Vec::new(), Err(why)),
        };
        let told = match foods.is_empty() && known.is_empty() {
            true => kitchen.told(&ing.name),
            false => None,
        };
        let optional = [ing, defined].iter().any(|i| {
            i.modifiers().contains(Modifiers::OPT)
                || says_optional(&i.name)
                || i.note.as_deref().is_some_and(says_optional)
        });
        lines.push(Line {
            name: ing.name.clone(),
            amount: ing.quantity.as_ref().map(|q| q.to_string()),
            note: ing.note.clone(),
            optional,
            foods,
            known,
            told,
            grams,
        });
    }
    let mut totals = Vec::new();
    for (key, name, unit) in &kitchen.nutrients {
        let mut amount = Range::one(0.0);
        let mut covered = 0;
        for l in &lines {
            let Ok((grams, how)) = &l.grams else {
                continue;
            };
            // What it has of the nutrient, by its food; by each it may be, in its own grams, where it
            // has any, over all of them.
            let of = |(n, food): (usize, &Food)| {
                let own = match how {
                    How::AnyOf(each) => each[n].1.as_ref().map_or(*grams, |(g, _)| *g),
                    _ => *grams,
                };
                let per_100 = kitchen.amounts.get(&food.fdc_id)?.get(key)?;
                Some(own.times(Range::one(per_100 / 100.0)))
            };
            let each: Option<Vec<Range>> = l.foods.iter().enumerate().map(of).collect();
            if let Some(has) = each.and_then(|e| e.into_iter().reduce(Range::over)) {
                amount = amount.plus(has);
                covered += 1;
            }
        }
        totals.push(Total {
            nutrient: key.clone(),
            name: name.clone(),
            unit: unit.clone(),
            amount,
            lines: covered,
        });
    }
    Ok(Report {
        title: recipe.metadata.title().map(str::to_string),
        servings: match recipe.metadata.servings() {
            Some(Servings::Number(n)) if n >= 1 => Some(n),
            _ => None,
        },
        vegan: weakest(&lines, Diet::Vegan),
        vegetarian: weakest(&lines, Diet::Vegetarian),
        on_labels: on_labels(&lines),
        lines,
        totals,
    })
}

/// An amount as a report shows it: to 0.1, and "<0.1" for one above 0 that rounds to 0.0.
pub fn shown(x: f64) -> String {
    let s = format!("{x:.1}");
    if s == "0.0" && x > 0.0 {
        "<0.1".into()
    } else {
        s
    }
}

/// A range as a report shows it: one amount when both ends show the same, else "low–high".
pub fn shown_range(r: Range) -> String {
    let (low, high) = (shown(r.low), shown(r.high));
    if low == high {
        low
    } else {
        format!("{low}–{high}")
    }
}

/// A Markdown table cell's text.
fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

/// USDA's texts, each in backticks, joined by semicolons.
fn code(texts: &[String]) -> String {
    texts
        .iter()
        .map(|t| format!("`{t}`"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn state(s: &str) -> String {
    s.replace('_', " ")
}

impl How {
    fn said(&self) -> String {
        match self {
            How::Mass => "by the unit's definition".into(),
            How::Portions(t) if t.len() == 1 => format!("USDA's portion {}", code(t)),
            How::Portions(t) => format!("USDA's portions {}", code(t)),
            How::PortionsByNote(t) if t.len() == 1 => {
                format!("USDA's portion the note names, {}", code(t))
            }
            How::PortionsByNote(t) => format!("USDA's portions the note names, {}", code(t)),
            How::PortionsByName(t) if t.len() == 1 => {
                format!("USDA's portion its name's words name, {}", code(t))
            }
            How::PortionsByName(t) => {
                format!("USDA's portions its name's words name, {}", code(t))
            }
            How::PortionsByUnit(t) if t.len() == 1 => {
                format!("USDA's portion the unit's words name, {}", code(t))
            }
            How::PortionsByUnit(t) => {
                format!("USDA's portions the unit's words name, {}", code(t))
            }
            How::Unsized(size, how) => {
                format!("{}, which `{size}` does not choose among", how.said())
            }
            How::Pack(u) => format!("by the weight the line gives one `{u}`"),
            How::PackDrained(u, drained, whole) => format!(
                "by the weight the line gives one `{u}`, less its liquid: USDA's can is {} g drained of {} g",
                shown(*drained),
                shown(*whole)
            ),
            How::Density(t) => format!("grams per millilitre from USDA's {}", code(t)),
            How::Whole(t) if t.len() == 1 => {
                format!("whole items, by USDA's portion {}", code(t))
            }
            How::Whole(t) => format!("whole items, by USDA's portions {}", code(t)),
            How::WholeByNote(t) if t.len() == 1 => {
                format!("whole items, by USDA's portion the note names, {}", code(t))
            }
            How::WholeByNote(t) => {
                format!(
                    "whole items, by USDA's portions the note names, {}",
                    code(t)
                )
            }
            How::WholeByName(t) if t.len() == 1 => {
                format!(
                    "whole items, by USDA's portion its name's words name, {}",
                    code(t)
                )
            }
            How::WholeByName(t) => {
                format!(
                    "whole items, by USDA's portions its name's words name, {}",
                    code(t)
                )
            }
            How::Named(u, how) => format!("`{u}`, its name's unit: {}", how.said()),
            How::AnyOf(each) => {
                let of = |(i, g): &(String, Weighed)| match g {
                    Ok((g, how)) => format!("{i} {}, {}", shown_range(*g), how.said()),
                    Err(why) => format!("{i} none, as {}", why.said()),
                };
                format!(
                    "the range over what it may be: {}",
                    each.iter().map(of).collect::<Vec<_>>().join("; ")
                )
            }
        }
    }
}

impl NoGrams {
    fn said(&self) -> String {
        match self {
            NoGrams::NoIngredient => "its name is no ingredient's alias".into(),
            NoGrams::Short(side) => {
                format!("its name gives a choice, and `{side}` may be short for a longer name")
            }
            NoGrams::Side(side, why) => format!("of its choice, {side}: {}", why.said()),
            NoGrams::Unclear(w) => format!("`{w}` leaves unclear which USDA food it is"),
            NoGrams::NoForm(s) => format!("its ingredient has no form {}", state(s)),
            NoGrams::States(s) => format!(
                "its note names more than one state: {}",
                s.iter().map(|s| state(s)).collect::<Vec<_>>().join(", ")
            ),
            NoGrams::NoUsda(food) => {
                format!("no one USDA food is {food}, so nothing of it is in the totals")
            }
            NoGrams::NoAmount => "it has no amount".into(),
            NoGrams::TextAmount(t) => format!("its amount is text, `{t}`"),
            NoGrams::NoWhole => {
                "its amount has no unit, and the food has no USDA portion of one whole item".into()
            }
            NoGrams::NoNamedPortion(u) => {
                format!("its name's unit is `{u}`, and the food has no USDA portion in it")
            }
            NoGrams::Unit(u) => format!("`{u}` is no mass, volume or count unit"),
            NoGrams::NoPortion(u) => format!("the food has no USDA portion to use in `{u}`"),
            NoGrams::OtherShape(u) => format!(
                "USDA's portion {} is of the food ground, cut or grown to another size",
                match u {
                    Some(u) => format!("in `{u}`"),
                    None => "of a whole one".into(),
                }
            ),
            NoGrams::Drained(u) => {
                format!("`{u}` weighs the food with its liquid, and USDA weighs it drained")
            }
        }
    }
}

impl Line {
    /// The line as a report names it: "red lentils, 1 cup (dry)".
    fn said(&self) -> String {
        let mut s = self.name.clone();
        if let Some(a) = &self.amount {
            s.push_str(&format!(", {a}"));
        }
        if let Some(n) = &self.note {
            s.push_str(&format!(" ({n})"));
        }
        if self.optional && !says_optional(&s) {
            s.push_str(" (optional)");
        }
        s
    }

    /// What to check of a line left unknown for `diet`, each with the food it is of where the line
    /// may be another too: if all of it holds, the line is fit. None where VBCI cannot say.
    fn checks(&self, diet: Diet) -> Option<Vec<(Option<String>, String)>> {
        let words = |id: &str| id.replace('-', " ");
        let of_food = |f: &Food| {
            let check = diet.of(&f.vegan_if, &f.vegetarian_if).clone();
            (
                words(&f.ingredient),
                diet.of(&f.vegan, &f.vegetarian).clone(),
                check,
            )
        };
        // An ingredient beside a food USDA lacks has no reason, and is named by its id.
        let of_known = |k: &Known| {
            let name = if k.why.is_empty() {
                words(&k.name)
            } else {
                k.name.clone()
            };
            let check = diet.of(&k.vegan_if, &k.vegetarian_if).clone();
            (name, diet.of(&k.vegan, &k.vegetarian).clone(), check)
        };
        let each: Vec<(String, String, Option<String>)> = match (&self.foods[..], &self.told) {
            ([], Some(t)) => {
                let checks = diet.of(&[][..], &t.vegetarian_if[..]);
                let of = checks.iter().map(|c| (None, c.clone()));
                return (!checks.is_empty()).then(|| of.collect());
            }
            ([], None) => self.known.iter().map(of_known).collect(),
            (foods, _) => foods.iter().map(of_food).collect(),
        };
        let (_, answer, check) = each.first()?;
        if each.iter().all(|(_, a, c)| (a, c) == (answer, check)) {
            return Some(vec![(None, check.clone()?)]);
        }
        let mut checks = Vec::new();
        let ruled_out = each.iter().filter(|(_, a, _)| a == "no");
        let ruled_out: Vec<&str> = ruled_out.map(|(name, ..)| name.as_str()).collect();
        if !ruled_out.is_empty() {
            checks.push((None, format!("not {}", ruled_out.join(" or "))));
        }
        let mut unknown: Vec<(Vec<&str>, String)> = Vec::new();
        for (name, _, check) in each.iter().filter(|(_, a, _)| a == "unknown") {
            let check = check.clone()?;
            match unknown.iter_mut().find(|(_, c)| *c == check) {
                Some((names, _)) => names.push(name),
                None => unknown.push((vec![name], check)),
            }
        }
        // One check of every food the line may still be needs no word of which.
        let every = unknown.len() == 1 && each.iter().all(|(_, a, _)| a != "yes");
        let of = |names: Vec<&str>| (!every).then(|| names.join(" or "));
        checks.extend(unknown.into_iter().map(|(names, c)| (of(names), c)));
        Some(checks)
    }
}

impl Report {
    /// The names of the optional lines an answer holds without.
    fn left_out(&self, a: &Answer) -> String {
        let names = a.without.iter().map(|&i| self.lines[i].name.as_str());
        names.collect::<Vec<_>>().join("; ")
    }

    /// The report's Markdown, for the recipe at `path`: its title, `origin`, a paragraph saying
    /// where the report came from, and the rest.
    pub fn markdown(&self, path: &str, origin: &str) -> String {
        let mut out = format!(
            "# {}\n\n{origin}\n\n\
             How sure each number is comes from how it was reached: each line says how its grams\n\
             were reached, or why it has none; an amount the data does not pin to one number is\n\
             the range of what it gives; and each total says how many of the recipe's lines it\n\
             covers. Grams and amounts are rounded to 0.1, and one above 0 that rounds to 0.0 is\n\
             shown as <0.1.\n\n",
            self.title.as_deref().unwrap_or(path)
        );
        let with_grams = self.lines.iter().filter(|l| l.grams.is_ok()).count();
        if let Some(n) = self.servings {
            out.push_str(&format!("Serves {n}. "));
        }
        out.push_str(&format!(
            "Ingredient lines: {}, with grams: {with_grams}.\n\n## Diet\n\n\
             Vegan is The Vegan Society's definition and vegetarian the Vegetarian Society's\n\
             criteria (`docs/architecture.md`, \"Decided\"). A recipe's answer is the weakest of\n\
             its lines': no if one is, else unknown if one is, else yes. A line with no food is no\n\
             where its name is of a food from an animal (`diet/names.toml`), what a review answered\n\
             where it is of one USDA lacks (`without_usda.toml`), and what every form of its\n\
             ingredient is where its words leave open which it is, else unknown. A line\n\
             whose name is of several foods (`names.toml`) is what all of them are, else unknown.\n\
             An optional line decides nothing: where it would make the answer weaker, the answer\n\
             names it as left out. Where an answer is unknown, the list after the table says what to\n\
             check to settle it. What a few makes of a food hold, to look for on its label, comes\n\
             last, and changes no answer.\n\n\
             | diet | answer | decided by |\n|---|---|---|\n",
            self.lines.len()
        ));
        let diets = [
            (Diet::Vegan, &self.vegan),
            (Diet::Vegetarian, &self.vegetarian),
        ];
        for (diet, a) in diets {
            let because = |i: &usize| {
                let l = &self.lines[*i];
                let vegan = diet == Diet::Vegan;
                let of = |f: &Food| match vegan {
                    true => (f.vegan.clone(), f.vegan_basis.clone()),
                    false => (f.vegetarian.clone(), f.vegetarian_basis.clone()),
                };
                let why = match (&l.foods[..], &l.told) {
                    ([f], _) => of(f).1,
                    ([_, _, ..], _) => {
                        let may_be = l.foods.iter().map(|f| {
                            let (answer, basis) = of(f);
                            format!("{}: {answer}, {basis}", f.ingredient)
                        });
                        format!("may be {}", may_be.collect::<Vec<_>>().join("; "))
                    }
                    (_, Some(t)) if vegan && t.not_vegan || !vegan && t.not_vegetarian => {
                        format!("name: {}", t.names.join(", "))
                    }
                    _ if !l.known.is_empty() => {
                        let several = l.known.len() > 1;
                        let of = |k: &Known| {
                            let answer = if vegan { &k.vegan } else { &k.vegetarian };
                            let why = k.why.trim_end_matches('.');
                            match (several, why) {
                                (false, "") => format!("{} in any form: {answer}", k.name),
                                (false, _) => format!("no USDA food: {why}"),
                                (true, "") => format!("{}: {answer}", k.name),
                                (true, _) => format!("{}: {answer}, {why}", k.name),
                            }
                        };
                        let of = l.known.iter().map(of).collect::<Vec<_>>().join("; ");
                        if several { format!("may be {of}") } else { of }
                    }
                    _ => "no food".into(),
                };
                format!("{} ({why})", l.name)
            };
            let list = |at: &[usize]| at.iter().map(because).collect::<Vec<_>>().join("; ");
            let mut answer = a.answer.to_string();
            let mut by = match (a.answer, a.lines.len()) {
                (_, 0) => "no line".to_string(),
                ("yes", n) if n == self.lines.len() => "every line".to_string(),
                ("yes", _) => "every line that is not optional".to_string(),
                _ => list(&a.lines),
            };
            if !a.without.is_empty() {
                answer = format!("{answer}, leaving out {}", self.left_out(a));
                by.push_str(&format!("; left out: {}", list(&a.without)));
            }
            let diet = diet.name();
            out.push_str(&format!("| {diet} | {} | {} |\n", cell(&answer), cell(&by)));
        }
        for (diet, a) in diets {
            if a.checks.is_empty() && a.unanswered.is_empty() {
                continue;
            }
            let without = match a.without.is_empty() {
                true => String::new(),
                false => format!(", leaving out {},", self.left_out(a)),
            };
            let name = diet.of("Vegan", "Vegetarian");
            out.push_str(&format!("\n{name}{without} if all of this holds:\n\n"));
            for c in &a.checks {
                out.push_str(&format!("- {}: {}\n", c.of.join("; "), c.holds));
            }
            if !a.unanswered.is_empty() {
                let of = a.unanswered.join("; ");
                let holds = "VBCI does not know, so its label or maker must say it is";
                out.push_str(&format!("- {of}: {holds} {}\n", diet.name()));
            }
        }
        // A recipe that is no for both diets has nothing for a label to change.
        if !self.on_labels.is_empty() && diets.iter().any(|(_, a)| a.answer != "no") {
            out.push_str("\nTo look for on a label, though no answer turns on it:\n\n");
            for c in &self.on_labels {
                out.push_str(&format!("- {}: {}\n", c.of.join("; "), c.holds));
            }
        }
        out.push_str("\n## Lines\n\n| line | food | grams | how the grams were reached |\n");
        out.push_str("|---|---|---|---|\n");
        for l in &self.lines {
            let shown = |f: &Food| {
                let (i, state) = (&f.ingredient, state(&f.state));
                format!("{i}, {state}: {} ({})", f.description, f.fdc_id)
            };
            let food = match &l.foods[..] {
                [] => "none".into(),
                foods => foods.iter().map(shown).collect::<Vec<_>>().join("; or "),
            };
            let (grams, how) = match &l.grams {
                Ok((g, how)) => (shown_range(*g), how.said()),
                Err(why) => ("none".into(), why.said()),
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                cell(&l.said()),
                cell(&food),
                grams,
                cell(&how)
            ));
        }
        out.push_str("\n## Nutrients\n\n");
        if self.lines.iter().any(|l| l.optional) {
            out.push_str("The totals count the optional lines too.\n\n");
        }
        match self.servings {
            Some(_) => {
                out.push_str("| nutrient | unit | total | per serving | lines it covers |\n");
                out.push_str("|---|---|---|---|---|\n");
            }
            None => {
                out.push_str("| nutrient | unit | total | lines it covers |\n");
                out.push_str("|---|---|---|---|\n");
            }
        }
        for t in &self.totals {
            let per = match self.servings {
                Some(n) => format!(
                    " {} |",
                    shown_range(t.amount.times(Range::one(1.0 / n as f64)))
                ),
                None => String::new(),
            };
            out.push_str(&format!(
                "| {} | {} | {} |{per} {} of {} |\n",
                cell(&t.name),
                t.unit,
                shown_range(t.amount),
                t.lines,
                self.lines.len()
            ));
        }
        out.push_str("\n## Lines without grams\n\n");
        let without: Vec<&Line> = self.lines.iter().filter(|l| l.grams.is_err()).collect();
        if without.is_empty() {
            out.push_str("None: every line has grams.\n");
        }
        for l in without {
            if let Err(why) = &l.grams {
                out.push_str(&format!("- {}: {}.\n", l.said(), why.said()));
            }
        }
        out
    }
}

/// The names of the recipes in `recipes/` under `root`, sorted: each file's name less `.cook`.
/// Err on a file there that is not a `.cook` file.
pub fn recipe_names(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join(RECIPES_DIR);
    let mut names = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{RECIPES_DIR}: {e}"))? {
        let file = entry.map_err(|e| e.to_string())?.file_name();
        let file = file.to_string_lossy();
        match file.strip_suffix(".cook") {
            Some(name) if !name.is_empty() => names.push(name.to_string()),
            _ => return Err(format!("{RECIPES_DIR}/{file} is not a .cook file")),
        }
    }
    names.sort();
    Ok(names)
}

/// What a report in `docs/recipes/` says of where it came from.
fn generated(path: &str) -> String {
    format!(
        "Generated by `cargo run -p balaena-warehouse -- recipes` from `{path}`\n\
         and `export/datapackage.json`; the test `the_recipe_reports_are_current` fails\n\
         when this file differs from what that would write. Change the recipe or the records,\n\
         not this file."
    )
}

/// Each recipe's report, its path and text, for the recipes in `recipes/` under `root` read
/// against the export there: what `cargo run -p balaena-warehouse -- recipes` writes.
pub fn reports(root: &Path) -> Result<Vec<(String, String)>, String> {
    let export = Export::load(root)?;
    let mut out = Vec::new();
    for name in recipe_names(root)? {
        let path = format!("{RECIPES_DIR}/{name}.cook");
        let text = fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        let report = analyze(&text, &export).map_err(|e| format!("{path}: {e}"))?;
        out.push((
            format!("{REPORTS_DIR}/{name}.md"),
            report.markdown(&path, &generated(&path)),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Lineage, Type};

    fn table(name: &str, fields: &[(&str, Type)], rows: Vec<Vec<Value>>) -> Table {
        Table {
            name: name.into(),
            description: String::new(),
            fields: fields
                .iter()
                .map(|(n, kind)| Field {
                    name: n.to_string(),
                    kind: *kind,
                    description: None,
                })
                .collect(),
            primary_key: Vec::new(),
            foreign_keys: Vec::new(),
            rows,
        }
    }

    fn s(x: &str) -> Value {
        Value::String(x.into())
    }

    fn i(x: i64) -> Value {
        Value::Integer(x)
    }

    fn n(x: f64) -> Value {
        Value::Number(x)
    }

    /// A small export: seven foods, the portions and nutrients these tests read, and the
    /// ingredients that link them. Garlic's two clove portions agree; raw onion's two cup portions
    /// do not; lemon juice has no tablespoon portion; red lentils have no value for sugars.
    fn kitchen() -> Export {
        use Type::{Boolean, Integer, Number, String as Text};
        let food = |id: i64, d: &str, vegan: &str, vb: &str, veg: &str, gb: &str| {
            vec![
                i(id),
                s("sr-legacy"),
                s(d),
                s("c"),
                s(vegan),
                s(vb),
                s(veg),
                s(gb),
            ]
        };
        let plant = "category: plant";
        let food_diet = table(
            "food_diet",
            &[
                ("fdc_id", Integer),
                ("dataset", Text),
                ("description", Text),
                ("category", Text),
                ("vegan", Text),
                ("vegan_basis", Text),
                ("vegetarian", Text),
                ("vegetarian_basis", Text),
            ],
            vec![
                food(1, "Garlic, raw", "yes", plant, "yes", plant),
                food(2, "Onions, raw", "yes", plant, "yes", plant),
                food(3, "Onions, cooked", "yes", plant, "yes", plant),
                food(4, "Lemon juice, raw", "yes", plant, "yes", plant),
                food(
                    5,
                    "Cheese, parmesan, grated",
                    "no",
                    "category: dairy_and_egg",
                    "unknown",
                    "rule: Cheese",
                ),
                food(6, "Lentils, pink or red, raw", "yes", plant, "yes", plant),
                food(
                    7,
                    "Soup, vegetable broth",
                    "unknown",
                    "category: mixed",
                    "unknown",
                    "category: mixed",
                ),
                food(8, "Chickpeas, raw", "yes", plant, "yes", plant),
                food(
                    9,
                    "Chickpeas, canned, drained solids",
                    "yes",
                    plant,
                    "yes",
                    plant,
                ),
                food(11, "Tomatoes, canned", "yes", plant, "yes", plant),
                food(
                    12,
                    "Spinach, canned, drained solids",
                    "yes",
                    plant,
                    "yes",
                    plant,
                ),
                food(13, "Spinach, frozen", "yes", plant, "yes", plant),
                food(
                    14,
                    "Cream, fluid",
                    "no",
                    "category: dairy_and_egg",
                    "yes",
                    "category: dairy_and_egg",
                ),
            ],
        );
        // Listed out of order: totals follow position.
        let nutrient = table(
            "nutrient",
            &[
                ("nutrient", Text),
                ("position", Integer),
                ("name", Text),
                ("unit", Text),
            ],
            vec![
                vec![s("sugars"), i(2), s("Sugars, total"), s("G")],
                vec![s("energy"), i(1), s("Energy"), s("KCAL")],
            ],
        );
        let amount = |id: i64, k: &str, a: f64| vec![i(id), s(k), n(a)];
        let food_nutrient = table(
            "food_nutrient",
            &[("fdc_id", Integer), ("nutrient", Text), ("amount", Number)],
            vec![
                amount(1, "energy", 149.0),
                amount(1, "sugars", 1.0),
                amount(2, "energy", 40.0),
                amount(2, "sugars", 4.24),
                amount(3, "energy", 44.0),
                amount(4, "energy", 22.0),
                amount(5, "energy", 420.0),
                amount(6, "energy", 358.0),
                amount(7, "energy", 5.0),
            ],
        );
        let (cup, tsp) = (236.588236, 4.928921);
        let portion = |id: i64, kind: &str, unit: &str, g: f64, ml: Option<f64>, t: &str| {
            vec![
                i(id),
                s(kind),
                s(unit),
                n(g),
                ml.map_or(Value::Null, |m| n(g / m)),
                s(t),
                s(t),
            ]
        };
        let mut portions = vec![
            portion(1, "count", "clove", 3.0, None, "clove"),
            portion(1, "count", "clove", 3.0, None, "cloves"),
            portion(1, "volume", "tsp", 2.8, Some(tsp), "tsp"),
            portion(2, "volume", "c", 160.0, Some(cup), "cup, chopped"),
            portion(2, "volume", "c", 115.0, Some(cup), "cup, sliced"),
            portion(2, "count", "small", 70.0, None, "small"),
            portion(2, "count", "medium", 110.0, None, "medium (2-1/2\" dia)"),
            portion(2, "count", "large", 150.0, None, "large"),
            portion(
                2,
                "count",
                "slice",
                14.0,
                None,
                "slice, medium (1/8\" thick)",
            ),
            portion(
                2,
                "count",
                "slice",
                38.0,
                None,
                "slice, large (1/4\" thick)",
            ),
            portion(3, "count", "medium", 94.0, None, "medium"),
            portion(5, "mass", "oz", 28.35, None, "oz"),
            portion(6, "volume", "c", 192.0, Some(cup), "cup"),
            portion(7, "volume", "c", 221.0, Some(cup), "cup"),
            portion(9, "count", "can", 250.0, None, "can drained"),
            // The same can with its liquid: 10 is no form's food, only the canned form's undrained.
            portion(10, "count", "can", 400.0, None, "can (total can contents)"),
            portion(11, "count", "can", 190.0, None, "can"),
            portion(12, "count", "can", 200.0, None, "can"),
            portion(13, "count", "package", 284.0, None, "package (10 oz)"),
            portion(14, "volume", "c", 120.0, Some(cup), "cup, whipped"),
            portion(
                14,
                "volume",
                "c",
                240.0,
                Some(cup),
                "cup, fluid (yields 2 cups whipped)",
            ),
        ];
        // Foundation's kind: a measure unit's name, and no modifier.
        for (unit, t, g, ml) in [
            ("c", "cup", 244.0, cup),
            ("fl oz", "fl oz", 30.5, 29.573529),
        ] {
            portions.push(vec![
                i(4),
                s("volume"),
                s(unit),
                n(g),
                n(g / ml),
                s(t),
                Value::Null,
            ]);
        }
        let portion = table(
            "portion",
            &[
                ("fdc_id", Integer),
                ("kind", Text),
                ("unit", Text),
                ("grams_per_unit", Number),
                ("grams_per_ml", Number),
                ("unit_text", Text),
                ("modifier", Text),
            ],
            portions,
        );
        let count_unit = table(
            "count_unit",
            &[
                ("unit", Text),
                ("whole", Boolean),
                ("size", Boolean),
                ("pack", Boolean),
            ],
            [
                ("can", false, false, true),
                ("clove", false, false, false),
                ("head", true, false, false),
                ("large", true, true, false),
                ("medium", true, true, false),
                ("package", false, false, true),
                ("slice", false, false, false),
                ("small", true, true, false),
            ]
            .iter()
            .map(|(u, w, z, p)| {
                vec![
                    s(u),
                    Value::Boolean(*w),
                    Value::Boolean(*z),
                    Value::Boolean(*p),
                ]
            })
            .collect(),
        );
        let count_unit_name = table(
            "count_unit_name",
            &[("name", Text), ("unit", Text)],
            vec![
                vec![s("can"), s("can")],
                vec![s("cans"), s("can")],
                vec![s("clove"), s("clove")],
                vec![s("cloves"), s("clove")],
                vec![s("head"), s("head")],
                vec![s("large"), s("large")],
                vec![s("medium"), s("medium")],
                vec![s("package"), s("package")],
                vec![s("slice"), s("slice")],
                vec![s("slices"), s("slice")],
            ],
        );
        let ingredient_alias = table(
            "ingredient_alias",
            &[("alias", Text), ("ingredient", Text)],
            [
                ("garlic", "garlic"),
                ("garlic cloves", "garlic"),
                ("garlic slices", "garlic"),
                ("onion", "onion"),
                ("onion slices", "onion"),
                ("lemon juice", "lemon-juice"),
                ("parmesan", "parmesan"),
                ("red lentils", "red-lentils"),
                ("vegetable broth", "vegetable-broth"),
                ("chickpeas", "chickpeas"),
                ("tomatoes", "tomato"),
                ("spinach", "spinach"),
                ("large onion", "onion"),
                ("cream", "cream"),
                ("granulated garlic", "granulated-garlic"),
                ("storage onions", "storage-onion"),
            ]
            .iter()
            .map(|(a, b)| vec![s(a), s(b)])
            .collect(),
        );
        let ingredient_alias_unit = table(
            "ingredient_alias_unit",
            &[("alias", Text), ("unit", Text)],
            [
                ("garlic cloves", "clove"),
                ("garlic slices", "slice"),
                ("onion slices", "slice"),
                ("large onion", "large"),
            ]
            .iter()
            .map(|(a, u)| vec![s(a), s(u)])
            .collect(),
        );
        let shared_name_unit = table(
            "shared_name_unit",
            &[("name", Text), ("unit", Text)],
            vec![vec![s("bulb slices"), s("slice")]],
        );
        let complete_name = table(
            "complete_name",
            &[("name", Text)],
            vec![vec![s("broth")], vec![s("parmesan")]],
        );
        let shared_name_ingredient = table(
            "shared_name_ingredient",
            &[("name", Text), ("position", Integer), ("ingredient", Text)],
            // Listed out of order: a line's foods follow position.
            [
                ("bulbs", 2, "onion"),
                ("bulbs", 1, "garlic"),
                ("bulb slices", 1, "garlic"),
                ("bulb slices", 2, "onion"),
                ("granules", 1, "granulated-garlic"),
                ("granules", 2, "garlic"),
                ("dry things", 1, "granulated-garlic"),
                ("dry things", 2, "red-lentils"),
                ("hard cheese", 1, "parmesan"),
                ("hard cheese", 2, "cream"),
                ("topping", 1, "parmesan"),
                ("topping", 2, "garlic"),
            ]
            .iter()
            .map(|(n, at, of)| vec![s(n), i(*at), s(of)])
            .collect(),
        );
        let ingredient_origin = table(
            "ingredient_origin",
            &[("ingredient", Text), ("origin", Text)],
            [
                ("garlic", "harvested"),
                ("onion", "harvested"),
                ("lemon-juice", "none"),
                ("parmesan", "none"),
                ("red-lentils", "harvested"),
                ("vegetable-broth", "none"),
                ("chickpeas", "harvested"),
                ("tomato", "harvested"),
                ("spinach", "harvested"),
                ("cream", "none"),
                ("granulated-garlic", "made_from"),
                ("storage-onion", "harvested"),
            ]
            .iter()
            .map(|(of, origin)| vec![s(of), s(origin)])
            .collect(),
        );
        let ingredient_form = table(
            "ingredient_form",
            &[
                ("ingredient", Text),
                ("state", Text),
                ("is_default", Boolean),
                ("fdc_id", Integer),
                ("undrained_fdc_id", Integer),
            ],
            // Onion's default listed second: the default is the form marked so, not the first.
            [
                ("garlic", "raw", true, 1, None),
                ("onion", "cooked", false, 3, None),
                ("onion", "raw", true, 2, None),
                ("lemon-juice", "raw", true, 4, None),
                ("parmesan", "as_sold", true, 5, None),
                ("red-lentils", "dry", true, 6, None),
                ("vegetable-broth", "as_sold", true, 7, None),
                ("chickpeas", "dry", true, 8, None),
                ("chickpeas", "canned", false, 9, Some(10)),
                ("tomato", "canned", true, 11, None),
                ("spinach", "frozen", true, 13, None),
                ("spinach", "canned", false, 12, None),
                ("cream", "as_sold", true, 14, None),
                ("granulated-garlic", "dry", true, 1, None),
                ("storage-onion", "raw", true, 2, None),
            ]
            .iter()
            .map(|(a, st, d, f, u)| {
                vec![
                    s(a),
                    s(st),
                    Value::Boolean(*d),
                    i(*f),
                    u.map_or(Value::Null, i),
                ]
            })
            .collect(),
        );
        let ingredient_form_if_named = table(
            "ingredient_form_if_named",
            &[("ingredient", Text), ("state", Text), ("portion", Text)],
            vec![vec![s("cream"), s("as_sold"), s("cup, whipped")]],
        );
        let ingredient_form_not_by = table(
            "ingredient_form_not_by",
            &[("ingredient", Text), ("state", Text), ("portion", Text)],
            [
                ("granulated-garlic", "dry", "clove"),
                ("granulated-garlic", "dry", "cloves"),
                ("granulated-garlic", "dry", "tsp"),
                ("storage-onion", "raw", "small"),
                ("storage-onion", "raw", "medium (2-1/2\" dia)"),
                ("storage-onion", "raw", "cup, sliced"),
            ]
            .iter()
            .map(|(i, st, p)| vec![s(i), s(st), s(p)])
            .collect(),
        );
        let ingredient_unclear_if = table(
            "ingredient_unclear_if",
            &[("ingredient", Text), ("word", Text)],
            vec![
                vec![s("spinach"), s("chopped")],
                vec![s("parmesan"), s("shredded")],
            ],
        );
        let diet_check = table(
            "diet_check",
            &[
                ("fdc_id", Integer),
                ("vegan_if", Text),
                ("vegetarian_if", Text),
            ],
            vec![
                vec![i(5), Value::Null, s("made without animal rennet")],
                vec![i(7), s("labelled vegan"), s("labelled vegetarian")],
            ],
        );
        let diet_note = table(
            "diet_note",
            &[("fdc_id", Integer), ("says", Text)],
            vec![vec![i(9), s("some makes hold sugar")]],
        );
        let diet_name = table(
            "diet_name",
            &[
                ("name", Text),
                ("vegan", Text),
                ("vegetarian", Text),
                ("vegetarian_if", Text),
            ],
            [
                ("chicken", s("no")),
                ("duck", s("no")),
                ("cheese", Value::Null),
                ("cheddar", Value::Null),
                ("eggs", Value::Null),
                ("ice cream", Value::Null),
                ("cream", Value::Null),
            ]
            .into_iter()
            .map(|(name, vegetarian)| {
                let check = match vegetarian {
                    Value::Null => s(&format!("{name} checked")),
                    _ => Value::Null,
                };
                vec![s(name), s("no"), vegetarian, check]
            })
            .collect(),
        );
        let diet_name_beside = table(
            "diet_name_beside",
            &[("word", Text)],
            vec![vec![s("boneless")], vec![s("thighs")], vec![s("optional")]],
        );
        // A name, its two answers and why, with what to check where one is unknown.
        let answered = |[name, vegan, vegetarian, why]: [&str; 4]| {
            let check = |answer: &str| match answer {
                "unknown" => s(&format!("{name} checked")),
                _ => Value::Null,
            };
            let vegan = [s(vegan), check(vegan)];
            [
                vec![s(name)],
                vegan.to_vec(),
                vec![s(vegetarian), check(vegetarian), s(why)],
            ]
            .concat()
        };
        let food_without_usda = table(
            "food_without_usda",
            &[
                ("name", Text),
                ("food", Text),
                ("vegan", Text),
                ("vegan_if", Text),
                ("vegetarian", Text),
                ("vegetarian_if", Text),
                ("why", Text),
            ],
            [
                ("nooch", ["nooch", "yes", "yes", "A fungus."]),
                ("yeast flakes", ["nooch", "yes", "yes", "A fungus."]),
                (
                    "dijon mustard",
                    ["dijon mustard", "unknown", "unknown", "Wine."],
                ),
            ]
            .into_iter()
            .map(|(name, of)| [vec![s(name)], answered(of)].concat())
            .collect(),
        );
        let diet_label = table(
            "diet_label",
            &[
                ("word", Text),
                ("vegan", Text),
                ("vegan_if", Text),
                ("vegetarian", Text),
                ("vegetarian_if", Text),
                ("why", Text),
            ],
            vec![
                answered(["vegan", "yes", "yes", "Asked for."]),
                answered(["vegetarian", "unknown", "yes", "May hold milk."]),
            ],
        );
        Export {
            name: "kitchen".into(),
            title: String::new(),
            description: String::new(),
            licenses: Vec::new(),
            sources: Vec::new(),
            lineage: Lineage {
                zips: Vec::new(),
                wikidata: Vec::new(),
                records: Vec::new(),
            },
            tables: vec![
                food_diet,
                diet_check,
                diet_note,
                diet_name,
                diet_name_beside,
                food_without_usda,
                diet_label,
                nutrient,
                food_nutrient,
                portion,
                count_unit,
                count_unit_name,
                ingredient_alias,
                ingredient_alias_unit,
                shared_name_unit,
                shared_name_ingredient,
                complete_name,
                ingredient_origin,
                ingredient_form,
                ingredient_form_if_named,
                ingredient_form_not_by,
                ingredient_unclear_if,
            ],
        }
    }

    fn report(src: &str) -> Report {
        analyze(src, &kitchen()).unwrap()
    }

    /// The one food a line is, if it has one.
    fn the_food(foods: Vec<Food>) -> Option<Food> {
        assert!(foods.len() < 2, "{foods:?}");
        foods.into_iter().next()
    }

    /// The one line of a one-line recipe.
    fn line(src: &str) -> Line {
        let r = report(src);
        assert_eq!(r.lines.len(), 1, "{src}");
        r.lines[0].clone()
    }

    fn grams(src: &str) -> Weighed {
        line(src).grams
    }

    fn texts(t: &[&str]) -> Vec<String> {
        t.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_line_s_food_is_its_alias_s_ingredient_in_the_note_s_state() {
        let food = |src: &str| {
            let found = the_food(line(src).foods);
            found.map(|f| (f.ingredient, f.state, f.fdc_id))
        };
        let is = |i: &str, st: &str, f: i64| Some((i.to_string(), st.to_string(), f));
        assert_eq!(
            food("@Onion{1%medium}"),
            is("onion", "raw", 2),
            "the default"
        );
        assert_eq!(food("@onion{1%medium}(cooked)"), is("onion", "cooked", 3));
        assert_eq!(
            food("@onion{1%medium}(Cooked, sliced)"),
            is("onion", "cooked", 3)
        );
        assert_eq!(
            food("@onion{1%medium}(precooked)"),
            is("onion", "raw", 2),
            "a state is named by a whole word"
        );
        assert_eq!(
            food("@red lentils{1%cup}(dry)"),
            is("red-lentils", "dry", 6)
        );
        assert_eq!(
            food("@vegetable broth{1%cup}(as sold)"),
            is("vegetable-broth", "as_sold", 7)
        );
        let none = |src: &str, why: NoGrams| {
            let l = line(src);
            assert_eq!((the_food(l.foods), l.grams), (None, Err(why)), "{src}");
        };
        let referred = report("@onion{1%medium}(cooked), then @&onion{1%medium}.").lines;
        assert_eq!(
            referred[1].foods.first().map(|f| f.state.as_str()),
            Some("cooked"),
            "a reference reads its definition's note"
        );
        none("@salt{1%tsp}", NoGrams::NoIngredient);
        none("@onions{1%medium}", NoGrams::NoIngredient);
        none(
            "@red lentils{1%cup}(cooked)",
            NoGrams::NoForm("cooked".into()),
        );
        none(
            "@onion{1%cup}(raw or cooked)",
            NoGrams::States(texts(&["raw", "cooked"])),
        );
    }

    #[test]
    fn each_way_a_line_s_grams_are_reached() {
        let one = |x: f64| Range::one(x);
        let both = |low: f64, high: f64| Range { low, high };
        assert_eq!(grams("@parmesan{30%g}"), Ok((one(30.0), How::Mass)));
        assert_eq!(
            grams("@parmesan{1%oz}"),
            Ok((one(28.349523125), How::Mass)),
            "by the unit's definition, not USDA's 28.35 g portion"
        );
        assert_eq!(
            grams("@garlic{3%cloves}"),
            Ok((one(9.0), How::Portions(texts(&["clove", "cloves"])))),
            "portions that agree"
        );
        assert_eq!(
            grams("@garlic{3%cloves}(cloves)"),
            Ok((one(9.0), How::Portions(texts(&["clove", "cloves"])))),
            "portions that agree, whatever the note names"
        );
        assert_eq!(
            grams("@garlic{2-3%cloves}"),
            Ok((both(6.0, 9.0), How::Portions(texts(&["clove", "cloves"])))),
            "a range amount"
        );
        assert_eq!(
            grams("@garlic{1%tsp}"),
            Ok((one(2.8), How::Portions(texts(&["tsp"])))),
            "a volume portion in the line's unit"
        );
        assert_eq!(
            grams("@garlic{1%Tsp}"),
            Ok((one(2.8), How::Portions(texts(&["tsp"])))),
            "a unit read lowercased, as a portion's is"
        );
        assert_eq!(
            grams("@onion{1%medium}"),
            Ok((one(110.0), How::Portions(texts(&["medium (2-1/2\" dia)"]))))
        );
        let cups = How::Portions(texts(&["cup, chopped", "cup, sliced"]));
        assert_eq!(
            grams("@onion{1%cup}"),
            Ok((both(115.0, 160.0), cups.clone())),
            "portions that disagree, and no note"
        );
        assert_eq!(
            grams("@onion{1%cup}(chopped)"),
            Ok((one(160.0), How::PortionsByNote(texts(&["cup, chopped"])))),
            "the note names one"
        );
        assert_eq!(
            grams("@onion{1%cup}(finely chopped)"),
            Ok((one(160.0), How::PortionsByNote(texts(&["cup, chopped"])))),
            "a note of words for how the food is prepared alone, each read"
        );
        assert_eq!(
            grams("@onion{1%cup}(chopped or sliced)"),
            Ok((both(115.0, 160.0), cups)),
            "another word in the note, and its words are not, as one run, in either portion's text"
        );
        assert_eq!(
            grams("@red lentils{1/2%cup}"),
            Ok((one(96.0), How::Portions(texts(&["cup"]))))
        );
        let whole = How::Whole(texts(&["small", "medium (2-1/2\" dia)", "large"]));
        assert_eq!(
            grams("@onion{1}"),
            Ok((both(70.0, 150.0), whole.clone())),
            "no unit: whole items, by the portions in units marked whole, not the slice"
        );
        assert_eq!(
            grams("@onion{1-2}"),
            Ok((both(70.0, 300.0), whole.clone())),
            "a range of whole items"
        );
        assert_eq!(
            grams("@onion{1}(chopped)"),
            Ok((both(70.0, 150.0), whole)),
            "the note's words are in no whole item's text"
        );
        assert_eq!(
            grams("@onion{1}(medium)"),
            Ok((
                one(110.0),
                How::WholeByNote(texts(&["medium (2-1/2\" dia)"]))
            )),
            "the note names one whole item; the slice's text holds it too, but a slice is not whole"
        );
        assert_eq!(
            grams("@onion{2}(cooked)"),
            Ok((one(188.0), How::Whole(texts(&["medium"])))),
            "the cooked form's one whole item"
        );
        let cloves = How::Named(
            "clove".into(),
            Box::new(How::Portions(texts(&["clove", "cloves"]))),
        );
        assert_eq!(
            grams("@garlic cloves{2}"),
            Ok((one(6.0), cloves.clone())),
            "no unit, and an alias ending in a count unit's name: that unit"
        );
        assert_eq!(
            grams("@Garlic  Cloves{2}"),
            Ok((one(6.0), cloves)),
            "the name read as an alias is"
        );
        assert_eq!(
            grams("@garlic cloves{1%tsp}"),
            Ok((one(2.8), How::Portions(texts(&["tsp"])))),
            "a unit the line gives wins over its name's"
        );
        let slices = texts(&["slice, medium (1/8\" thick)", "slice, large (1/4\" thick)"]);
        assert_eq!(
            grams("@onion slices{3}"),
            Ok((
                both(42.0, 114.0),
                How::Named("slice".into(), Box::new(How::Portions(slices.clone())))
            )),
            "its name's unit, not whole items"
        );
        assert_eq!(
            grams("@onion slices{1}(large)"),
            Ok((
                one(38.0),
                How::Named(
                    "slice".into(),
                    Box::new(How::PortionsByNote(texts(&["slice, large (1/4\" thick)"])))
                )
            )),
            "the note names one of its name's unit's portions"
        );
        assert_eq!(
            grams("@onion{1%slice}"),
            Ok((both(14.0, 38.0), How::Portions(slices))),
            "a unit not marked whole is still read in its own unit"
        );
        let (g, how) = grams("@lemon juice{2%tbsp}").unwrap();
        assert_eq!(how, How::Density(texts(&["cup", "fl oz"])));
        let tbsp: f64 = 2.0 * 14.786764;
        let (fl_oz, cup) = (tbsp * 30.5 / 29.573529, tbsp * 244.0 / 236.588236);
        assert!((g.low - fl_oz.min(cup)).abs() < 1e-9, "{g:?}");
        assert!((g.high - fl_oz.max(cup)).abs() < 1e-9, "{g:?}");
        assert_eq!(shown_range(g), "30.5");
    }

    /// What a unit's text says beside the unit's name: after a comma or in parentheses, it chooses
    /// among portions before the note does; a size before a count unit's name does too, and where no
    /// portion's text has it, every portion counts and the line says so. A unit cooklang does not
    /// know the spelling of is read as the one it spells.
    #[test]
    fn a_unit_is_read_with_the_words_beside_its_name() {
        let one = |x: f64| Range::one(x);
        let cloves = How::Portions(texts(&["clove", "cloves"]));
        assert_eq!(
            grams("@garlic{3%cloves, minced}"),
            Ok((one(9.0), cloves.clone()))
        );
        assert_eq!(
            grams("@garlic{3%cloves (9 g)}"),
            Ok((one(9.0), cloves.clone()))
        );
        let chopped = How::PortionsByUnit(texts(&["cup, chopped"]));
        assert_eq!(
            grams("@onion{1%cup, chopped}"),
            Ok((one(160.0), chopped.clone()))
        );
        assert_eq!(
            grams("@onion{1%cup (chopped)}(sliced)"),
            Ok((one(160.0), chopped)),
            "the unit's words before the note's"
        );
        assert_eq!(
            grams("@onion{2%large slices}"),
            Ok((
                one(76.0),
                How::PortionsByUnit(texts(&["slice, large (1/4\" thick)"]))
            ))
        );
        assert_eq!(
            grams("@garlic{2%large cloves}"),
            Ok((one(6.0), How::Unsized("large".into(), Box::new(cloves)))),
            "no clove's text has a size"
        );
        assert_eq!(
            grams("@onion{2%lbs}"),
            Ok((one(2.0 * 453.59237), How::Mass)),
            "cooklang knows lb, not lbs"
        );
        for unit in ["head cloves", "big cloves", "large", "large garlic"] {
            assert!(grams(&format!("@garlic{{2%{unit}}}")).is_err(), "{unit}");
        }
        assert_eq!(
            grams("@garlic{2%head cloves}"),
            Err(NoGrams::Unit("head cloves".into())),
            "a whole unit that is no size"
        );
        assert_eq!(
            grams("@large onion{2}"),
            Ok((
                one(300.0),
                How::Named("large".into(), Box::new(How::Portions(texts(&["large"]))))
            )),
            "an alias starting with a size"
        );
    }

    /// Cream's whipped cup weighs only a line whose unit or note names it, and then beside the
    /// poured cup, whose text says "whipped" too. The poured cup alone gives its density.
    #[test]
    fn a_portion_to_name_weighs_only_a_line_that_names_it() {
        let (whipped, fluid) = ("cup, whipped", "cup, fluid (yields 2 cups whipped)");
        let both = Range {
            low: 120.0,
            high: 240.0,
        };
        for (src, grams, texts) in [
            ("@cream{1%cup}", Range::one(240.0), &[fluid][..]),
            ("@cream{1%cup}(cold)", Range::one(240.0), &[fluid]),
            ("@cream{1%cup, whipped}", both, &[whipped, fluid]),
            ("@cream{1%cup}(whipped)", both, &[whipped, fluid]),
        ] {
            let l = line(src);
            let (got, how) = l.grams.unwrap_or_else(|e| panic!("{src}: {e:?}"));
            assert_eq!(got, grams, "{src}");
            let How::Portions(t) = how else {
                panic!("{src}: {how:?}");
            };
            assert_eq!(t, texts, "{src}");
        }
        let (tbsp, how) = grams("@cream{16%tbsp}").unwrap();
        assert!((tbsp.low - 240.0).abs() < 0.01 && tbsp.low == tbsp.high);
        assert_eq!(how, How::Density(texts(&[fluid])));
    }

    /// A portion of the food in another shape weighs no line, named or not, and the line says so;
    /// a weight the line gives still does, as do the portions the form keeps.
    #[test]
    fn a_portion_of_another_shape_weighs_no_line() {
        let shape = |u: &str| NoGrams::OtherShape(Some(u.into()));
        for (src, why) in [
            ("@granulated garlic{1%tsp}", shape("tsp")),
            ("@granulated garlic{1%cup}", shape("cup")),
            ("@granulated garlic{2%cloves}", shape("cloves")),
            ("@granulated garlic{1}", NoGrams::NoWhole),
            ("@storage onions{1%medium}", shape("medium")),
        ] {
            assert_eq!(line(src).grams, Err(why), "{src}");
        }
        for (src, g) in [
            ("@granulated garlic{10%g}", 10.0),
            ("@storage onions{2}", 300.0),
            ("@storage onions{1%cup}", 160.0),
            ("@storage onions{1%cup}(sliced)", 160.0),
        ] {
            assert_eq!(grams(src).unwrap().0, Range::one(g), "{src}");
        }
        let report = report("@granulated garlic{1%tsp}").markdown("a.cook", "");
        let said = "USDA's portion in `tsp` is of the food ground, cut or grown to another size";
        assert!(report.contains(said), "{report}");
    }

    /// Each word before an alias, or in a note, that names a state, and a name read whole first. A
    /// state with no form is not another's: fresh lentils are not dry ones.
    #[test]
    fn a_name_s_first_word_may_name_its_state() {
        let state =
            |src: &str| the_food(line(src).foods).map(|f| format!("{} {}", f.ingredient, f.state));
        for (src, want) in [
            ("@fresh onion{1%medium}", Some("onion raw")),
            ("@Cooked  Onion{1%medium}", Some("onion cooked")),
            ("@dried chickpeas{1%cup}", Some("chickpeas dry")),
            ("@dry chickpeas{1%can}", Some("chickpeas dry")),
            ("@tinned chickpeas{1%cup}", Some("chickpeas canned")),
            ("@frozen spinach{1%cup}", Some("spinach frozen")),
            // The name's state comes before the note's.
            ("@fresh onion{1%medium}(or 1 tbsp dried)", Some("onion raw")),
            ("@chickpeas{1%cup}(dried)", Some("chickpeas dry")),
            ("@onion{1%medium}(fresh)", Some("onion raw")),
            // "freshly" is another word, and a state's word alone, or after the name, is no name.
            ("@onion{1%medium}(freshly chopped)", Some("onion raw")),
            ("@fresh onion rings{1%medium}", None),
            ("@fresh{1%medium}", None),
            ("@onion fresh{1%medium}", None),
            ("@big onion{1%medium}", None),
            // Sun-dried is another food, not a word for dry.
            ("@sun-dried chickpeas{1%cup}", None),
            ("@fresh red lentils{1%cup}", None),
        ] {
            assert_eq!(state(src).as_deref(), want, "{src}");
        }
        assert_eq!(
            grams("@fresh red lentils{1%cup}"),
            Err(NoGrams::NoForm("raw".into()))
        );
        assert_eq!(
            line("@onion{1%medium}(fresh or cooked)").grams,
            Err(NoGrams::States(texts(&["raw", "cooked"])))
        );
        // A bare count counts in the unit the alias ends in, whatever word is before it.
        let whole = grams("@garlic cloves{2}");
        assert!(whole.is_ok());
        assert_eq!(grams("@fresh garlic cloves{2}"), whole);
    }

    /// A name is read past words for how its food is prepared, before it or after a comma or in
    /// parentheses, and they choose among the food's portions as a note's do. A name with any other
    /// word is not read.
    #[test]
    fn a_name_is_read_past_how_its_food_is_prepared() {
        let chopped = grams("@onion{1%cup}(chopped)").unwrap().0;
        let by_name = How::PortionsByName(texts(&["cup, chopped"]));
        for src in [
            "@chopped onion{1%cup}",
            "@finely chopped onion{1%cup}",
            "@fresh chopped onion{1%cup}",
            "@chopped fresh onion{1%cup}",
            "@onion, finely chopped{1%cup}",
            "@onion (chopped){1%cup}",
            "@onion (optional, chopped and chilled){1%cup}",
            "@cold onion (fresh, chopped){1%cup}",
        ] {
            assert_eq!(grams(src), Ok((chopped, by_name.clone())), "{src}");
        }
        // A word no portion's text has chooses none, and the note's words come before the name's.
        let any = grams("@onion{1%cup}");
        assert!(any.is_ok());
        for src in [
            "@onion (optional){1%cup}",
            "@room temperature onion{1%cup}",
            "@onion, at room temperature{1%cup}",
            "@very cold onion{1%cup}",
            "@organic onion{1%cup}",
            // An end says what is done to it, how it is cut, how much there is and what it is for.
            "@onion (alternative){1%cup}",
            "@onion (2 cups){1%cup}",
            "@onion ((80g)){1%cup}",
            "@onion (from about 2 large onions){1%cup}",
            "@onion, peeled and cut into 1/2-inch pieces{1%cup}",
            "@onion, cut into large sliced pieces{1%cup}",
            "@onion, lightly crushed{1%cup}",
            "@onion (optional, for serving){1%cup}",
            "@onion, plus more to serve{1%cup}",
            "@onion (or less){1%cup}",
        ] {
            assert_eq!(grams(src), any, "{src}");
        }
        assert_eq!(
            grams("@chilled onion{1%cup}(chopped)"),
            grams("@onion{1%cup}(chopped)")
        );
        // The alias in it keeps its unit.
        assert_eq!(
            grams("@garlic cloves, minced{2}"),
            grams("@garlic cloves{2}")
        );
        for src in [
            "@onion, chopped with its skin{1%cup}",
            "@onion, ash{1%cup}",
            "@onion (2%){1%cup}",
            "@onion (2 ashes){1%cup}",
            "@onion (red){1%cup}",
            "@onion or ash{1%cup}",
            "@onion (or ash){1%cup}",
            "@onion (chopped or sliced){1%cup}",
            "@finely onion{1%cup}",
            "@soft onion{1%cup}",
            "@optional onion{1%cup}",
            "@fresh cooked onion{1%cup}",
            "@chopped{1%cup}",
            "@(chopped){1%cup}",
        ] {
            let l = line(src);
            assert_eq!(l.grams, Err(NoGrams::NoIngredient), "{src}");
            assert!(l.foods.is_empty(), "{src}");
        }
    }

    /// A word that leaves what a food is made of as it is gives the line its ingredient's diet answer,
    /// and no food and no grams. So does one that leaves unclear which of a harvested food's forms it
    /// is, and a state with nothing added that its record lacks. What is made, dried, canned or
    /// roasted may hold something else, so it has no answer.
    #[test]
    fn a_word_that_adds_nothing_leaves_the_diet_answer() {
        let of = |src: &str| {
            let l = line(src);
            assert!(l.foods.is_empty() && l.grams.is_err(), "{src}");
            let known = l.known.iter();
            let known = known.map(|k| format!("{} {} {}", k.name, k.vegan, k.vegetarian));
            known.collect::<Vec<_>>().join("; ")
        };
        for (src, expected) in [
            ("@toasted garlic{1%clove}", "garlic yes yes"),
            ("@raw, peeled garlic{1%clove}", "garlic yes yes"),
            ("@freshly ground garlic{1%clove}", "garlic yes yes"),
            ("@coarse chopped garlic{1%clove}", "garlic yes yes"),
            ("@onion, peeled and boiled{1}", "onion yes yes"),
            ("@crushed parmesan{1%cup}", "parmesan no unknown"),
            (
                "@crushed garlic or onion{1%cup}",
                "garlic yes yes; onion yes yes",
            ),
            // Its forms agree, whichever it is.
            ("@chopped spinach{1%cup}", "spinach yes yes"),
            ("@chickpeas{1%cup}(drained)", "chickpeas yes yes"),
            // A harvested food in a state its record lacks, and not one that is made.
            ("@frozen garlic{1%clove}", "garlic yes yes"),
            ("@garlic{1%clove}(fresh or frozen)", "garlic yes yes"),
            ("@fresh or frozen onion{1%cup}", "onion yes yes"),
            ("@fresh cream{1%cup}", ""),
            ("@shredded parmesan{1%cup}", ""),
            ("@dried garlic{1%clove}", ""),
            ("@canned garlic{1%clove}", ""),
            ("@roasted garlic{1%clove}", ""),
            ("@garlic, drained{1%cup}", ""),
            ("@toasted ash{1%cup}", ""),
            ("@toasted garlic or ash{1%cup}", ""),
        ] {
            assert_eq!(of(src), expected, "{src}");
        }
        let r = report("@toasted garlic{1%clove} @chopped spinach{1%cup}");
        assert_eq!((r.vegan.answer, r.vegetarian.answer), ("yes", "yes"));
        let said = report("@crushed parmesan{1%cup}").markdown("x.cook", "Printed.");
        assert!(
            said.contains("| vegan | no | crushed parmesan (parmesan in any form: no) |"),
            "{said}"
        );
        assert!(
            said.contains("- crushed parmesan: made without animal rennet"),
            "{said}"
        );
    }

    /// No word a name is read past is a food's name, or read as another kind of word too.
    #[test]
    fn no_word_a_name_is_read_past_is_a_food() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let kitchen = Kitchen::new(&Export::load(&root).unwrap()).unwrap();
        let is_read =
            |w: &str| preparation(w).is_some() || state_of(w).is_some() || ADVERBS.contains(&w);
        let ends = END_WORDS.iter().chain(&END_UNITS);
        for word in ends.clone().chain(&SAME_DIET_WORDS) {
            assert!(!kitchen.aliases.contains_key(*word), "{word}");
            assert!(!kitchen.animals.contains_key(*word), "{word}");
            assert!(!kitchen.labels.contains_key(*word), "{word}");
        }
        for word in SAME_DIET_WORDS {
            assert!(!is_read(word), "{word}");
        }
        let mut seen = BTreeSet::new();
        for word in ends {
            assert!(!is_read(word), "{word}");
            assert!(seen.insert(word), "{word} is listed twice");
        }
    }

    /// Where a word leaves unclear which food a name means, the line has none until it says: an
    /// ingredient's own such words, and a word for how a food is cut where its default form is dry.
    #[test]
    fn a_name_whose_word_leaves_its_food_unclear_finds_none() {
        let found = |src: &str| {
            let l = line(src);
            the_food(l.foods)
                .map(|f| format!("{} {}", f.ingredient, f.state))
                .ok_or_else(|| l.grams.unwrap_err())
        };
        for (src, word) in [
            ("@chopped spinach{1%cup}", "chopped"),
            ("@spinach, chopped{1%cup}", "chopped"),
            // A state does not make shredded parmesan the grated one: it has one form.
            ("@shredded parmesan{1%cup}", "shredded"),
            ("@shredded parmesan{1%cup}(as sold)", "shredded"),
            ("@sliced chickpeas{1%cup}", "sliced"),
            ("@chopped red lentils{1%cup}", "chopped"),
        ] {
            assert_eq!(found(src), Err(NoGrams::Unclear(word.into())), "{src}");
        }
        for (src, form) in [
            ("@frozen chopped spinach{1%cup}", "spinach frozen"),
            ("@chopped frozen spinach{1%cup}", "spinach frozen"),
            ("@chopped spinach{1%cup}(frozen)", "spinach frozen"),
            ("@chopped spinach{1%can}", "spinach canned"),
            ("@sliced spinach{1%cup}", "spinach frozen"),
            ("@grated parmesan{1%cup}", "parmesan as_sold"),
            ("@chopped chickpeas{1%can}", "chickpeas canned"),
            ("@chopped dried chickpeas{1%cup}", "chickpeas dry"),
            // Not a word for a cut.
            ("@cold chickpeas{1%cup}", "chickpeas dry"),
        ] {
            assert_eq!(found(src).as_deref(), Ok(form), "{src}");
        }
        assert_eq!(
            NoGrams::Unclear("chopped".into()).said(),
            "`chopped` leaves unclear which USDA food it is"
        );
    }

    /// A line in cans is of its ingredient's canned form, where it has one and the note names no
    /// state; a reference to it is too.
    #[test]
    fn a_line_in_cans_is_of_the_canned_form() {
        let state = |src: &str| {
            let states = report(src)
                .lines
                .into_iter()
                .map(|l| the_food(l.foods).unwrap().state);
            states.collect::<Vec<_>>()
        };
        for (src, expected) in [
            ("@chickpeas{1%cup}", "dry"),
            ("@chickpeas{1%can}", "canned"),
            ("@chickpeas{2%15-oz cans}", "canned"),
            ("@chickpeas{15%oz%can}", "canned"),
            ("@chickpeas{1%can}(dry)", "dry"),
            ("@chickpeas{1%can}(drained)", "canned"),
            ("@chickpeas, drained{1%can}", "canned"),
            ("@dried chickpeas{1%cup}(drained)", "dry"),
            ("@chickpeas{1%cup}(soaked and drained)", "dry"),
            ("@onion{1}(drained)", "raw"),
            ("@red lentils{1%can}", "dry"),
            ("@vegetable broth{1%can}", "as_sold"),
        ] {
            assert_eq!(state(src), [expected], "{src}");
        }
        assert_eq!(
            state("@chickpeas{2%cans}, then @&chickpeas{1%cup}."),
            ["canned", "canned"]
        );
        // What is drained is not dry.
        for src in ["@chickpeas{1%cup}(drained)", "@chickpeas, drained{1%cup}"] {
            assert_eq!(grams(src), Err(NoGrams::Unclear("drained".into())), "{src}");
        }
    }

    /// A pack that gives its weight weighs a food sold in it by that weight; a food USDA weighs
    /// drained, by the share of it that USDA's two cans give, or not at all where no record names
    /// the undrained one. A pack whose number is no weight, or that only a size describes, is not
    /// read, so USDA's portion is not taken for a pack that may be another.
    #[test]
    fn a_pack_that_gives_its_weight_is_weighed_by_it() {
        let oz = 28.349523125;
        let near = |src: &str, expected: f64, how: How| {
            let (g, got) = grams(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
            assert_eq!(got, how, "{src}");
            assert_eq!(g.low, g.high, "{src}");
            assert!((g.low - expected).abs() < 1e-9, "{src}: {g:?}");
        };
        let can = || How::Pack("can".into());
        near("@tomatoes{1%28-oz can}", 28.0 * oz, can());
        near("@tomatoes{2%14.5 ounce cans}", 29.0 * oz, can());
        near("@tomatoes{1%can (400g)}", 400.0, can());
        near("@tomatoes{28%oz%can}", 28.0 * oz, can());
        near("@vegetable broth{1%14-oz can}", 14.0 * oz, can());
        near(
            "@spinach{1%10-oz package}",
            10.0 * oz,
            How::Pack("package".into()),
        );
        let drained = || How::PackDrained("can".into(), 250.0, 400.0);
        near("@chickpeas{1%15-oz can}", 15.0 * oz * 0.625, drained());
        near("@chickpeas{15%oz%can}", 15.0 * oz * 0.625, drained());
        near("@chickpeas{2%can (15-oz.)}", 30.0 * oz * 0.625, drained());
        near("@tomatoes{1%can}", 190.0, How::Portions(texts(&["can"])));
        let why = |src: &str, no: NoGrams| assert_eq!(grams(src), Err(no), "{src}");
        // No weight, and no pack.
        for (src, unit) in [
            ("@tomatoes{1%cup%can}", "cup%can"),
            ("@tomatoes{1%oz%cup}", "oz%cup"),
        ] {
            why(src, NoGrams::Unit(unit.into()));
        }
        why(
            "@spinach{1%14-oz can}",
            NoGrams::Drained("14-oz can".into()),
        );
        why(
            "@red lentils{1%15-oz can}",
            NoGrams::NoPortion("15-oz can".into()),
        );
        for unit in [
            "small can",
            "303 can",
            "can (303 x 406)",
            "12-cup can",
            "0-oz can",
        ] {
            why(
                &format!("@tomatoes{{1%{unit}}}"),
                NoGrams::Unit(unit.into()),
            );
        }
    }

    #[test]
    fn a_report_says_how_a_unit_s_words_and_a_pack_were_read() {
        let md = report(
            "@garlic{2%large cloves} @onion{1%cup, chopped} @tomatoes{1%28-oz can} \
             @chickpeas{1%15-oz can} @spinach{1%14-oz can}",
        )
        .markdown("x", "From x.");
        for said in [
            "| 6.0 | USDA's portions `clove`; `cloves`, which `large` does not choose among |",
            "| 160.0 | USDA's portion the unit's words name, `cup, chopped` |",
            "| 793.8 | by the weight the line gives one `can` |",
            "| 265.8 | by the weight the line gives one `can`, less its liquid: USDA's can is 250.0 g drained of 400.0 g |",
            "- spinach, 1 14-oz can: `14-oz can` weighs the food with its liquid, and USDA weighs it drained.\n",
        ] {
            assert!(md.contains(said), "{said}\n{md}");
        }
        assert_eq!(
            How::PortionsByUnit(texts(&["a", "b"])).said(),
            "USDA's portions the unit's words name, `a`; `b`"
        );
    }

    #[test]
    fn a_line_without_grams_says_why() {
        let why = |src: &str, no: NoGrams| {
            let l = line(src);
            assert!(!l.foods.is_empty(), "{src} has a food");
            assert_eq!(l.grams, Err(no), "{src}");
        };
        why("@garlic{}", NoGrams::NoAmount);
        why("@garlic", NoGrams::NoAmount);
        why("@garlic{to taste}", NoGrams::TextAmount("to taste".into()));
        why("@garlic{1}", NoGrams::NoWhole);
        why("@garlic slices{2}", NoGrams::NoNamedPortion("slice".into()));
        why(
            "@onion slices{2}(cooked)",
            NoGrams::NoNamedPortion("slice".into()),
        );
        why("@garlic{1%pinch}", NoGrams::Unit("pinch".into()));
        why("@garlic{2%cm}", NoGrams::Unit("cm".into()));
        why("@red lentils{1%clove}", NoGrams::NoPortion("clove".into()));
        why("@parmesan{1%cup}", NoGrams::NoPortion("cup".into()));
        let err = analyze("@onion{1}(a) and @&onion{1}(b).", &kitchen()).unwrap_err();
        assert!(err.contains("Note not allowed in reference"), "{err}");
    }

    /// A line whose name is of several foods is each of them, in the state it gives, less one dry by
    /// default where a word says it is cut. Its grams are the one they share, or the range over those
    /// with a portion for it, and none where one of them is known to weigh otherwise.
    #[test]
    fn a_shared_name_is_each_food_it_may_mean() {
        let of = |src: &str| {
            let foods = line(src).foods.into_iter();
            foods.map(|f| f.ingredient).collect::<Vec<_>>().join(" ")
        };
        for (src, want) in [
            ("@bulbs{1}", "garlic onion"),
            ("@chopped bulbs{1}", "garlic onion"),
            ("@raw bulbs{1}", "garlic onion"),
            ("@granules{1%g}", "granulated-garlic garlic"),
            ("@minced granules{1%g}", "garlic"),
        ] {
            assert_eq!(of(src), want, "{src}");
        }
        assert_eq!(
            line("@cooked bulbs{1}").grams,
            Err(NoGrams::NoForm("cooked".into())),
            "garlic has no cooked form"
        );
        assert_eq!(of("@dry things{1%g}"), "granulated-garlic red-lentils");
        assert_eq!(
            line("@chopped dry things{1%g}").grams,
            Err(NoGrams::Unclear("chopped".into())),
            "none is fresh"
        );
        assert_eq!(grams("@bulbs{30%g}"), Ok((Range::one(30.0), How::Mass)));
        let (range, how) = grams("@bulbs{2%cloves}").unwrap();
        assert_eq!(range, Range::one(6.0));
        let clove = How::Portions(texts(&["clove", "cloves"]));
        let none = NoGrams::NoPortion("cloves".into());
        assert_eq!(
            how,
            How::AnyOf(vec![
                ("garlic".into(), Ok((Range::one(6.0), clove))),
                ("onion".into(), Err(none.clone())),
            ])
        );
        // A teaspoon: garlic's portion, 2.8 g, within the onion's cups, sliced to chopped.
        let (range, _) = grams("@bulbs{1%tsp}").unwrap();
        assert!((range.low - 2.4).abs() < 0.01 && (range.high - 3.33).abs() < 0.01);
        let slices = Range {
            low: 28.0,
            high: 76.0,
        };
        assert_eq!(grams("@bulb slices{2}").unwrap().0, slices, "its unit");
        for (src, why) in [
            ("@bulbs{1%can}", NoGrams::NoPortion("can".into())),
            ("@bulbs", NoGrams::NoAmount),
            ("@granules{1%tsp}", NoGrams::OtherShape(Some("tsp".into()))),
        ] {
            assert_eq!(line(src).grams, Err(why), "{src}");
        }
    }

    /// Its answer is the one its foods share, else unknown; and a total counts it over all of them,
    /// each in its own grams, where each has a value.
    #[test]
    fn a_shared_name_answers_where_its_foods_agree() {
        let answers = |src: &str| {
            let r = report(src);
            (r.vegan.answer, r.vegetarian.answer)
        };
        assert_eq!(answers("@bulbs{1}"), ("yes", "yes"));
        assert_eq!(answers("@topping{1%g}"), ("unknown", "unknown"));
        assert_eq!(answers("@hard cheese{1%g}"), ("no", "unknown"));
        let energy = |src: &str| {
            let t = report(src).totals.remove(0);
            (t.nutrient, shown_range(t.amount), t.lines)
        };
        let is = |g: &str, n| ("energy".to_string(), g.to_string(), n);
        assert_eq!(energy("@bulbs{100%g}"), is("40.0–149.0", 1));
        assert_eq!(energy("@hard cheese{100%g}"), is("0.0", 0));
        // 2.8 g of garlic, or 2.4 to 3.3 g of onion.
        assert_eq!(energy("@bulbs{1%tsp}"), is("1.0–4.2", 1));
        let text = report("@topping{1%clove}").markdown("a.cook", "");
        for said in [
            "topping (may be parmesan: no, category: dairy_and_egg; garlic: yes, category: plant)",
            "parmesan, as sold: Cheese, parmesan, grated (5); or garlic, raw: Garlic, raw (1)",
            "the range over what it may be: parmesan none, as the food has no USDA portion to use in",
            "garlic 3.0, USDA's portions",
        ] {
            assert!(text.contains(said), "{said:?} is not in {text}");
        }
    }

    /// On the export: a choice is each food it names, the end of the last name finishing one before
    /// it where that is a name; and one that may be cut short leaves the line without a food.
    #[test]
    fn a_name_that_gives_a_choice_is_each_food_it_names() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let line = |name: &str| {
            let r = analyze(&format!("@{name}{{100%g}}"), &export).unwrap();
            r.lines[0].clone()
        };
        let of = |name: &str| {
            let foods = line(name).foods.into_iter();
            foods.map(|f| f.ingredient).collect::<Vec<_>>().join(" ")
        };
        for (name, want) in [
            ("butter or vegetable oil", "butter vegetable-oil"),
            ("olive oil or butter", "olive-oil butter"),
            ("peanut oil (or vegetable oil)", "peanut-oil vegetable-oil"),
            (
                "honey, molasses, or maple syrup",
                "honey molasses maple-syrup",
            ),
            ("Pecans or walnuts (optional)", "pecans walnuts"),
            ("egg or egg white", "eggs egg-white"),
            ("green onions or red onion", "green-onion red-onion"),
            // "agave syrup" is agave too.
            ("maple syrup or agave", "maple-syrup agave-syrup"),
            // The last name's end is of each, the longest first.
            ("lemon or lime juice", "lemon-juice lime-juice"),
            (
                "fresh lemon, orange, or lime juice",
                "lemon-juice orange-juice lime-juice",
            ),
            (
                "red or yellow bell pepper",
                "red-bell-pepper yellow-bell-pepper",
            ),
            (
                "milk or dark chocolate",
                "milk-chocolate dark-chocolate-45 dark-chocolate-60 dark-chocolate-70",
            ),
            ("cashew or almond butter", "cashew-butter almond-butter"),
            // One food, said two ways, is in the line once.
            ("minced or grated garlic", "garlic"),
        ] {
            assert_eq!(of(name), want, "{name}");
        }
        for (name, short) in [
            ("walnut or almond butter", "walnut"),
            ("walnut or almond butter or water", "walnut"),
            ("pumpkin or butternut squash", "pumpkin"),
            ("lemon juice or lime", "lime"),
            ("dark chocolate or milk", "milk"),
            ("almond meal or flour", "flour"),
            ("coconut milk or cream", "cream"),
            // Butter and oil are complete, and here make almond butter and sesame oil.
            ("almond milk or butter", "butter"),
            ("sesame seeds or oil", "oil"),
        ] {
            let l = line(name);
            assert_eq!(l.grams, Err(NoGrams::Short(short.into())), "{name}");
            assert!(l.foods.is_empty(), "{name}");
        }
        for name in [
            "parsley or ash",
            "ash or parsley",
            "parsley or as needed",
            "or parsley",
            "garlic (whole, crushed, or minced)",
            "lemon zest or 1/8 teaspoon lemon juice",
        ] {
            assert_eq!(line(name).grams, Err(NoGrams::NoIngredient), "{name}");
        }
        // A state is of the sides after it too, up to one with its own.
        let states = |name: &str| {
            let foods = line(name).foods.into_iter();
            foods.map(|f| f.state).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(states("basil or thyme"), "raw dry");
        assert_eq!(states("dried basil or thyme"), "dry dry");
        assert_eq!(states("dried basil or fresh parsley"), "dry raw");
        assert_eq!(states("parsley or cilantro, fresh"), "raw raw");
        assert_eq!(
            line("frozen peas or honey").grams,
            Err(NoGrams::Side(
                "honey".into(),
                Box::new(NoGrams::NoForm("frozen".into()))
            ))
        );
        // Its answer is the one they share; a name no food is found for says no as it did.
        for (name, vegan) in [
            ("parsley or cilantro", "yes"),
            ("butter or vegetable oil", "unknown"),
            ("milk or cream", "no"),
            ("chicken or vegetable stock", "unknown"),
            ("bacon or guanciale ham", "unknown"),
            ("cheddar or cotija cheese", "no"),
        ] {
            let r = analyze(&format!("@{name}{{100%g}}"), &export).unwrap();
            assert_eq!(r.vegan.answer, vegan, "{name}");
        }
    }

    /// A food USDA lacks has a review's answers, and says plainly that it has no nutrients.
    #[test]
    fn a_food_usda_lacks_has_its_answers_and_no_nutrients() {
        let known = |name: &str| {
            let l = line(&format!("@{name}{{30%g}}"));
            let known = l.known.into_iter();
            let known = known.map(|k| format!("{} {}/{}", k.name, k.vegan, k.vegetarian));
            (known.collect::<Vec<_>>().join("; "), l.grams, l.foods)
        };
        let nooch = |name: &str| {
            let (is, grams, foods) = known(name);
            assert_eq!(is, "nooch yes/yes", "{name}");
            assert_eq!(grams, Err(NoGrams::NoUsda("nooch".into())), "{name}");
            assert!(foods.is_empty(), "{name}");
        };
        for name in [
            "nooch",
            "Yeast Flakes",
            "nooch (optional)",
            "dried yeast flakes, chopped",
        ] {
            nooch(name);
        }
        for name in ["nooch flakes", "cheesy nooch", "nooch (or as needed)"] {
            assert_eq!(known(name).0, "", "{name}");
        }
        // In a choice, each food is answered for, and where a side has none, none is.
        let (is, grams, foods) = known("garlic or nooch");
        assert_eq!(is, "garlic yes/yes; nooch yes/yes");
        let no_usda = Box::new(NoGrams::NoUsda("nooch".into()));
        assert_eq!(grams, Err(NoGrams::Side("nooch".into(), no_usda)));
        assert!(foods.is_empty());
        assert_eq!(known("nooch or ash").0, "");
        assert_eq!(known("garlic or onion").0, "", "both are USDA's");
        assert_eq!(known("nooch or canned garlic").0, "", "a side with no form");
        let answers = |src: &str| {
            let r = report(src);
            (r.vegan.answer, r.vegetarian.answer)
        };
        assert_eq!(answers("@nooch{1%cup} @garlic{1%clove}"), ("yes", "yes"));
        assert_eq!(answers("@garlic or nooch{}"), ("yes", "yes"));
        assert_eq!(answers("@dijon mustard{}"), ("unknown", "unknown"));
        // Where its foods' answers differ, a choice's is unknown.
        let (is, ..) = known("parmesan or dijon mustard");
        assert_eq!(is, "parmesan no/unknown; dijon mustard unknown/unknown");
        assert_eq!(answers("@parmesan or dijon mustard{}").0, "unknown");
        assert_eq!(answers("@nooch{} @chicken{}"), ("no", "no"));
        // None of it is in a total, whatever its amount.
        let with = report("@nooch{30%g} @garlic{100%g}");
        let without = report("@garlic{100%g}");
        assert_eq!(with.totals, without.totals);
        let said = report("@dijon mustard{1%tsp} @garlic{1%clove}").markdown("a.cook", "");
        for row in [
            "| vegan | unknown | dijon mustard (no USDA food: Wine) |",
            "- dijon mustard, 1 tsp: no one USDA food is dijon mustard, so nothing of it is in the totals.",
        ] {
            assert!(said.contains(row), "{row:?} is not in {said}");
        }
        let said = report("@parmesan or dijon mustard{}").markdown("a.cook", "");
        let row = "may be parmesan: no; dijon mustard: unknown, Wine)";
        assert!(said.contains(row), "{said}");
    }

    /// "Vegan butter" is vegan, as the recipe asks for one that is; a name that gives a second food
    /// is not answered by the first's label.
    #[test]
    fn a_label_answers_for_the_one_food_it_starts() {
        let of = |name: &str| {
            let r = report(&format!("@{name}{{1%cup}}"));
            (r.vegan.answer, r.vegetarian.answer)
        };
        for name in [
            "vegan butter",
            "Vegan Butter, chilled and chopped",
            "vegan sausage (13 oz)",
            "vegan chicken pieces (cut into 1-inch pieces)",
            "vegan parmesan (optional)",
        ] {
            assert_eq!(of(name), ("yes", "yes"), "{name}");
        }
        assert_eq!(of("vegetarian sausage"), ("unknown", "yes"));
        for name in [
            "vegan butter or butter",
            "vegan butter (or butter)",
            "vegan butter/butter",
            "vegan butter and eggs",
            "vegan butter, eggs",
            "vegan butter (not chilled)",
            "vegan",
            "vegan (butter)",
            "non-vegan butter",
            "veganish butter",
            "butter if not vegan",
        ] {
            assert_eq!(of(name), ("unknown", "unknown"), "{name}");
        }
        // It answers for no food's nutrients, and a food VBCI has is that food.
        assert_eq!(
            line("@vegan butter{1%cup}").grams,
            Err(NoGrams::NoIngredient)
        );
        assert!(line("@garlic{1%clove}").known.is_empty());
        assert_eq!(of("chicken"), ("no", "no"), "told by its name still");
        let said = report("@vegetarian sausage{1}").markdown("a.cook", "");
        let row = "| vegan | unknown | vegetarian sausage (no USDA food: May hold milk) |";
        assert!(said.contains(row), "{said}");
    }

    /// On the export: every name of a food USDA lacks finds it, and none is a food's told no.
    #[test]
    fn each_food_usda_lacks_is_found_by_its_names() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let kitchen = Kitchen::new(&export).unwrap();
        let (t, [name, food]) = columns(&export, "food_without_usda", ["name", "food"]).unwrap();
        assert!(t.rows.len() >= 60);
        for r in &t.rows {
            let (name, food) = (text(&r[name]).unwrap(), text(&r[food]).unwrap());
            let sides = kitchen.sides(name).unwrap();
            let known = kitchen.known(&sides, "", None);
            assert_eq!(known.len(), 1, "{name}");
            assert_eq!(known[0].name, food, "{name}");
            assert_eq!(kitchen.told(name), None, "{name}");
        }
        let vegan = |src: &str| analyze(src, &export).unwrap().vegan.answer;
        // A kind's name is read past the words any is.
        assert_eq!(
            vegan("@chopped nuts{1%cup} @fresh herbs{} @salad leaves{}"),
            "yes"
        );
        assert_eq!(
            vegan("@frozen mixed berries{} @berries (optional){}"),
            "yes"
        );
        // Where VBCI has the food, its state finds it, and a kind has the leaf, fresh or dried.
        assert_eq!(vegan("@fresh sage{} @dried sage{} @sage{}"), "yes");
        assert_eq!(vegan("@mustard{1%tsp}"), "unknown");
        assert_eq!(vegan("@nutritional yeast{1%cup} @aquafaba{}"), "yes");
        assert_eq!(vegan("@tamari or coconut aminos{1%Tbsp}"), "yes");
        assert_eq!(vegan("@Dijon mustard{1%tsp}"), "unknown");
        // Its last name's end finishes the first, as an ingredient's does.
        assert_eq!(vegan("@vanilla or almond extract{1%tsp}"), "yes");
        assert_eq!(vegan("@yellow or Dijon mustard{1%tsp}"), "unknown");
        let r = analyze("@rice or white vinegar{1%tsp}", &export).unwrap();
        let of: Vec<_> = r.lines[0].known.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(of, ["rice vinegar", "white-vinegar"]);
    }

    /// On the export: wine may be cleared with what is an animal's, so it, its vinegars and what is
    /// made with it have one answer, whether USDA has the food or not. A vinegar of no wine is a
    /// plant's.
    #[test]
    fn a_wine_and_its_vinegars_have_one_answer() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let of = |name: &str| {
            let r = analyze(&format!("@{name}{{1%tsp}}"), &export).unwrap();
            (r.vegan.answer, r.vegetarian.answer)
        };
        for name in [
            "red wine",
            "white wine",
            "red wine vinegar",
            "white wine vinegar",
            "champagne vinegar",
            "sherry vinegar",
            "balsamic vinegar",
            "white balsamic vinegar",
            "balsamic glaze",
            "dijon mustard",
            // Any of three, red wine's among them.
            "vinegar",
        ] {
            assert_eq!(of(name), ("unknown", "unknown"), "{name}");
        }
        for name in ["white vinegar", "apple cider vinegar", "rice vinegar"] {
            assert_eq!(of(name), ("yes", "yes"), "{name}");
        }
    }

    /// A choice has the range over its sides, and no grams where one side has none, as a cook may use
    /// that one: another name its food may go by, in `names.toml`, does not leave a side out so.
    #[test]
    fn a_choice_has_grams_where_each_side_has() {
        assert_eq!(
            grams("@garlic or onion{30%g}"),
            Ok((Range::one(30.0), How::Mass))
        );
        // A teaspoon: garlic's portion, 2.8 g, within the onion's cups, sliced to chopped.
        let (range, how) = grams("@garlic or onion{1%tsp}").unwrap();
        assert!((range.low - 2.4).abs() < 0.01 && (range.high - 3.33).abs() < 0.01);
        assert!(matches!(how, How::AnyOf(each) if each.len() == 2));
        let none = |side: &str, why| Err(NoGrams::Side(side.into(), Box::new(why)));
        let no_cloves = NoGrams::NoPortion("cloves".into());
        assert_eq!(
            grams("@garlic or onion{2%cloves}"),
            none("onion", no_cloves)
        );
        assert!(grams("@bulbs{2%cloves}").is_ok(), "a shared name's");
        assert!(grams("@parmesan or bulbs{2%cloves}").is_err());
        assert_eq!(
            grams("@garlic or granulated garlic{1%tsp}"),
            none("granulated garlic", NoGrams::OtherShape(Some("tsp".into())))
        );
        assert_eq!(grams("@garlic or onion"), Err(NoGrams::NoAmount));
        let r = report("@garlic or onion{100%g}");
        assert_eq!(shown_range(r.totals[0].amount), "40.0–149.0");
        let text = report("@garlic or onion{2%cloves} @parmesan or vegetable broth{1%g}");
        let text = text.markdown("a.cook", "");
        for said in [
            "garlic, raw: Garlic, raw (1); or onion, raw",
            "of its choice, onion: the food has no USDA portion to use in `cloves`",
        ] {
            assert!(text.contains(said), "{said:?} is not in {text}");
        }
    }

    #[test]
    fn a_recipe_s_diet_is_its_weakest_line_s() {
        let diet = |src: &str| {
            let r = report(src);
            (
                (r.vegan.answer, r.vegan.lines),
                (r.vegetarian.answer, r.vegetarian.lines),
            )
        };
        assert_eq!(
            diet("@garlic{1%clove} @onion{1%medium}"),
            (("yes", vec![0, 1]), ("yes", vec![0, 1]))
        );
        assert_eq!(
            diet("@garlic{1%clove} @vegetable broth{1%cup} @parmesan{30%g}"),
            (("no", vec![2]), ("unknown", vec![1, 2]))
        );
        assert_eq!(
            diet("@garlic{1%clove} @salt{1%tsp}"),
            (("unknown", vec![1]), ("unknown", vec![1])),
            "a line with no food"
        );
        assert_eq!(
            diet("@onion{1} @garlic{to taste}"),
            (("yes", vec![0, 1]), ("yes", vec![0, 1])),
            "lines without grams still have a food"
        );
        assert_eq!(
            diet("Boil the water."),
            (("unknown", vec![]), ("unknown", vec![])),
            "no line"
        );
    }

    #[test]
    fn an_unknown_answer_says_what_to_check() {
        let diets = |src: &str| {
            let r = report(src);
            [r.vegan, r.vegetarian].map(|a| {
                let said = a
                    .checks
                    .iter()
                    .map(|c| format!("{}: {}", c.of.join("; "), c.holds));
                (
                    a.answer,
                    said.collect::<Vec<_>>().join(" / "),
                    a.unanswered.join("; "),
                )
            })
        };
        let of = |src: &str, vegetarian: bool| {
            let [v, g] = diets(src);
            let (answer, checks, unanswered) = if vegetarian { g } else { v };
            assert_eq!(answer, "unknown", "{src}");
            [checks, unanswered]
        };
        let is = |checks: &str, unanswered: &str| [checks.to_string(), unanswered.to_string()];
        // An answer that is known has nothing to check.
        for src in [
            "@garlic{1%clove}",
            "@chicken thighs{2} @vegetable broth{1%cup}",
        ] {
            for (answer, checks, unanswered) in diets(src) {
                assert!(
                    answer != "unknown" && checks.is_empty() && unanswered.is_empty(),
                    "{src}"
                );
            }
        }
        // Only the lines that leave it unknown, each check once with every line it is of.
        let src = "@garlic{1%clove} @vegetable broth{1%cup} @salt{} @vegetable broth{2%cups}";
        assert_eq!(
            of(src, false),
            is("vegetable broth: labelled vegan", "salt")
        );
        assert_eq!(
            of(src, true),
            is("vegetable broth: labelled vegetarian", "salt")
        );
        // A name of a food from an animal, with each name's check, and one that rules the diet out.
        assert_eq!(
            of("@cheddar cheese{} @parmesan{}", true),
            is(
                "cheddar cheese: cheddar checked / cheddar cheese: cheese checked / parmesan: made without animal rennet",
                ""
            )
        );
        assert_eq!(
            of("@chicken or cheddar{}", true),
            is("", "chicken or cheddar")
        );
        // A food USDA lacks, and a label.
        assert_eq!(
            of("@dijon mustard{} @vegetarian sausage{}", false),
            is(
                "dijon mustard: dijon mustard checked / vegetarian sausage: vegetarian checked",
                ""
            )
        );
        // A choice: what rules the diet out is not to be used, and what may not be is checked.
        assert_eq!(
            of("@parmesan or garlic{}", false),
            is("parmesan or garlic: not parmesan", "")
        );
        assert_eq!(
            of("@parmesan or garlic{}", true),
            is(
                "parmesan or garlic, if parmesan: made without animal rennet",
                ""
            )
        );
        assert_eq!(
            of("@parmesan or dijon mustard{}", false),
            is(
                "parmesan or dijon mustard: not parmesan / parmesan or dijon mustard: dijon mustard checked",
                ""
            )
        );
        assert_eq!(
            of("@parmesan or dijon mustard{}", true),
            is(
                "parmesan or dijon mustard, if parmesan: made without animal rennet / parmesan or dijon mustard, if dijon mustard: dijon mustard checked",
                ""
            )
        );
        // An optional line is checked only if it is used.
        assert_eq!(
            of("@vegetable broth{} @?parmesan{} @salt (optional){}", true),
            is(
                "vegetable broth: labelled vegetarian / parmesan, if used: made without animal rennet",
                "salt (optional), if used"
            )
        );
        let said = report("@vegetable broth{1%cup} @salt{} @?chicken thighs{2}")
            .markdown("x.cook", "Printed.");
        let list = "\n\nVegan, leaving out chicken thighs, if all of this holds:\n\n\
                    - vegetable broth: labelled vegan\n\
                    - salt: VBCI does not know, so its label or maker must say it is vegan\n\n\
                    Vegetarian, leaving out chicken thighs, if all of this holds:\n\n\
                    - vegetable broth: labelled vegetarian\n\
                    - salt: VBCI does not know, so its label or maker must say it is vegetarian\n\n\
                    ## Lines\n";
        assert!(said.contains(list), "{said}");
        let said = report("@garlic{1%clove}").markdown("x.cook", "Printed.");
        assert!(!said.contains("if all of this holds"), "{said}");
    }

    #[test]
    fn a_report_says_what_a_few_makes_hold() {
        let of = |src: &str| {
            let r = report(src);
            let said = r
                .on_labels
                .iter()
                .map(|c| format!("{}: {}", c.of.join("; "), c.holds));
            (r.vegan.answer, said.collect::<Vec<_>>().join(" / "))
        };
        for (src, expected) in [
            ("@chickpeas{1%can}", "chickpeas"),
            ("@chickpeas{15%oz%can}", "chickpeas"),
            // Each line once, with every other it is of.
            ("@chickpeas{1%can} @chickpeas{2%cans}", "chickpeas"),
            ("@garlic{1} @?chickpeas{1%can}", "chickpeas, if used"),
            (
                "@chickpeas or garlic{1%can}",
                "chickpeas or garlic, if chickpeas",
            ),
            // Of which form, its words leave open: one of them has it.
            ("@chickpeas{1%cup}(drained)", "chickpeas"),
        ] {
            let said = format!("{expected}: some makes hold sugar");
            assert_eq!(of(src), ("yes", said), "{src}");
        }
        assert_eq!(report("@chickpeas{1%cup}(drained)").lines[0].known.len(), 1);
        // Dry ones have none.
        for src in ["@chickpeas{1%cup}", "@dried chickpeas{1%cup}"] {
            assert_eq!(of(src), ("yes", String::new()), "{src}");
        }
        let md = |src: &str| report(src).markdown("x.cook", "Printed.");
        let said = md("@chickpeas{1%can} @garlic{1%clove}");
        let list = "\n\nTo look for on a label, though no answer turns on it:\n\n\
                    - chickpeas: some makes hold sugar\n\n## Lines\n";
        assert!(said.contains(list), "{said}");
        // Nor has a recipe that is no whatever the label says.
        for src in ["@garlic{1%clove}", "@chickpeas{1%can} @chicken thighs{2}"] {
            assert!(!md(src).contains("To look for on a label"), "{src}");
        }
    }

    /// On the export: a few makes of these canned beans hold sugar, and their answer is yes still.
    #[test]
    fn canned_beans_a_few_makes_of_which_hold_sugar_say_so() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let of = |src: &str| {
            let r = analyze(src, &export).unwrap();
            let sugar = r.on_labels.iter().any(|c| c.holds.contains("sugar"));
            (r.vegan.answer, r.vegetarian.answer, sugar)
        };
        for bean in [
            "black beans",
            "chickpeas",
            "pinto beans",
            "great northern beans",
            "navy beans",
        ] {
            assert_eq!(
                of(&format!("@{bean}{{1%can}}")),
                ("yes", "yes", true),
                "{bean}"
            );
            assert_eq!(
                of(&format!("@dried {bean}{{1%cup}}")),
                ("yes", "yes", false),
                "{bean}"
            );
        }
        for bean in ["cannellini beans", "white beans"] {
            assert_eq!(
                of(&format!("@{bean}{{1%can}}")),
                ("yes", "yes", false),
                "{bean}"
            );
        }
    }

    /// Every name VBCI reads, on the export: each left unknown has something to check, and no other.
    #[test]
    fn each_name_left_unknown_says_what_to_check() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let mut names = BTreeSet::new();
        for (table, column) in [
            ("ingredient_alias", "alias"),
            ("shared_name", "name"),
            ("food_without_usda", "name"),
            ("diet_name", "name"),
        ] {
            let (t, [at]) = columns(&export, table, [column]).unwrap();
            names.extend(t.rows.iter().map(|r| text(&r[at]).unwrap().to_string()));
        }
        let lines: Vec<String> = names.iter().map(|n| format!("@{n}{{}}")).collect();
        let r = analyze(&lines.join("\n\n"), &export).unwrap();
        assert_eq!(r.lines.len(), names.len());
        let mut checked = 0;
        for l in &r.lines {
            for diet in [Diet::Vegan, Diet::Vegetarian] {
                let a = weakest(std::slice::from_ref(l), diet);
                assert!(a.unanswered.is_empty(), "{}: {diet:?}", l.name);
                assert_eq!(a.checks.is_empty(), a.answer != "unknown", "{}", l.name);
                checked += a.checks.len();
            }
        }
        assert!(checked >= 200, "{checked}");
        // Foods with one check share it, with no word of which where the line can be no other.
        let of = |line: &str| {
            let a = analyze(line, &export).unwrap().vegan;
            let of = a.checks.into_iter().map(|c| c.of.join("; "));
            of.collect::<Vec<_>>()
        };
        assert_eq!(of("@chocolate chips{}"), ["chocolate chips"; 2]);
        assert_eq!(
            of("@brown sugar or sugar or coconut sugar{}"),
            ["brown sugar or sugar or coconut sugar, if brown sugar or sugar"]
        );
    }

    #[test]
    fn a_timer_cooklang_does_not_read_refuses_no_recipe_but_one_of_food() {
        let lines = |src: &str| analyze(src, &kitchen()).map(|r| r.lines.len());
        for timer in [
            "2%weeks",
            "3%additional minutes",
            "125%°F",
            "12%inches",
            "overnight",
            "a while%minutes",
        ] {
            let src = format!("Rest @garlic{{1%clove}} for ~{{{timer}}} with @onion{{1}}.");
            // Each is one cooklang refuses, by a message this reads.
            assert!(parser().parse(&src).into_result().is_err(), "{timer}");
            assert_eq!(lines(&src), Ok(2), "{timer}");
        }
        assert_eq!(lines("Rest @garlic{1%clove} for ~{2%hours}."), Ok(1));
        for (timer, why) in [
            ("~{1/4%cup}", "Timer unit is not time: "),
            ("~butter{85%g}", "Timer unit is not time: "),
            ("~garlic{2%cloves}", "Unknown timer unit: cloves"),
        ] {
            let err = lines(&format!("Add @onion{{1}} and {timer} more.")).unwrap_err();
            assert!(err.contains(why), "{timer}: {err}");
        }
        // Another error refuses the recipe with a timer's beside it.
        assert!(lines("@garlic{1%clove} ~{2%weeks} @&&garlic{}(x) @{}").is_err());
    }

    #[test]
    fn an_optional_line_decides_nothing_and_is_named_as_left_out() {
        let diet = |src: &str| {
            let r = report(src);
            [r.vegan, r.vegetarian].map(|a| (a.answer, a.lines, a.without))
        };
        let without = |at: usize| ("yes", vec![0], vec![at]);
        // Each way a recipe says so, with a food and with none.
        for src in [
            "@garlic{1%clove} @parmesan (optional){30%g}",
            "@garlic{1%clove} @parmesan{30%g}(Optional, grated)",
            "@garlic{1%clove} @?parmesan{30%g}",
            "@garlic{1%clove} @?chicken thighs{2}",
        ] {
            assert_eq!(diet(src), [without(1), without(1)], "{src}");
        }
        assert_eq!(
            diet("@garlic{1%clove} @parmesan{30%g}(not optional)"),
            [("no", vec![1], vec![]), ("unknown", vec![1], vec![])]
        );
        assert_eq!(
            diet("@garlic{1%clove} @parmesan{30%g}(optional) @&parmesan{10%g}"),
            [("yes", vec![0], vec![1, 2]), ("yes", vec![0], vec![1, 2])],
            "a reference is as optional as its definition"
        );
        assert_eq!(
            diet("@garlic{1%clove} @salt{1%tsp} @parmesan{30%g}(optional)"),
            [("unknown", vec![1], vec![2]), ("unknown", vec![1], vec![])],
            "only a line that would weaken the answer is named"
        );
        assert_eq!(
            diet("@garlic{1%clove} @onion{1}(optional)"),
            [("yes", vec![0], vec![]), ("yes", vec![0], vec![])]
        );
        assert_eq!(
            diet("@parmesan{30%g} @chicken{1}(optional)"),
            [("no", vec![0], vec![]), ("unknown", vec![0], vec![1])]
        );
        assert_eq!(
            diet("@?garlic{1%clove} @?parmesan{30%g}"),
            [("no", vec![1], vec![]), ("unknown", vec![1], vec![])],
            "every line optional: each decides"
        );
        let said = report("@garlic{1%clove} @?chicken thighs{2} @cheddar{30%g}(optional)")
            .markdown("x.cook", "Printed.");
        for row in [
            "| vegan | yes, leaving out chicken thighs; cheddar | every line that is not optional; left out: chicken thighs (name: chicken); cheddar (name: cheddar) |",
            "| vegetarian | yes, leaving out chicken thighs; cheddar | every line that is not optional; left out: chicken thighs (name: chicken); cheddar (no food) |",
            "| chicken thighs, 2 (optional) | none |",
            "| cheddar, 30 g (optional) | none |",
            "The totals count the optional lines too.",
        ] {
            assert!(said.contains(row), "{row}\n{said}");
        }
        let said = report("@garlic{1%clove}").markdown("x.cook", "Printed.");
        assert!(said.contains("| vegan | yes | every line |"), "{said}");
        assert!(!said.contains("The totals count"), "{said}");
    }

    #[test]
    fn a_line_with_no_food_is_told_by_the_animal_in_its_name() {
        let told = |name: &str| {
            let l = line(&format!("@{name}{{}}"));
            assert!(l.foods.is_empty(), "{name}");
            l.told
                .map(|t| (t.names.join("+"), t.not_vegan, t.not_vegetarian))
        };
        let of = |names: &str, vegetarian| Some((names.to_string(), true, vegetarian));
        for (name, want) in [
            ("chicken", of("chicken", true)),
            ("Boneless  Chicken thighs", of("chicken", true)),
            ("chicken (optional)", of("chicken", true)),
            // Words any name is read past.
            ("frozen chicken, finely chopped", of("chicken", true)),
            ("cheddar cheese", of("cheddar+cheese", false)),
            // The longest name.
            ("ice cream", of("ice cream", false)),
            // Each name rules a diet out, or it is not.
            ("duck eggs", of("duck+eggs", false)),
            ("chicken or duck", of("chicken+duck", true)),
            ("chicken or cheddar", of("chicken+cheddar", false)),
            // Any other word, and the name says nothing.
            ("chicken of the woods", None),
            ("vegan cheese", None),
            ("chickens", None),
            ("chicken-less thighs", None),
            // A side of an "or" with no such name.
            ("cheese or tofu", None),
            ("cheese or thighs", None),
            ("thighs or cheese", None),
            // No name at all.
            ("boneless thighs", None),
        ] {
            assert_eq!(told(name), want, "{name}");
        }
        assert_eq!(line("@garlic{1%clove}").told, None, "a line with a food");
        let answers = |src: &str| {
            let r = report(src);
            (r.vegan.answer, r.vegetarian.answer, r.vegetarian.lines)
        };
        assert_eq!(
            answers("@garlic{1%clove} @chicken thighs{2} @salt{1%tsp}"),
            ("no", "no", vec![1])
        );
        assert_eq!(
            answers("@garlic{1%clove} @cheddar{30%g}"),
            ("no", "unknown", vec![1])
        );
        let said = report("@garlic{1%clove} @chicken thighs{2} @cheddar{30%g}")
            .markdown("x.cook", "Printed.");
        for row in [
            "| vegan | no | chicken thighs (name: chicken); cheddar (name: cheddar) |",
            "| vegetarian | no | chicken thighs (name: chicken) |",
        ] {
            assert!(said.contains(row), "{said}");
        }
    }

    /// The names of `diet/names.toml` on every name USDA gives a food: none is told no for a diet
    /// USDA's food is answered yes for. And on names that hold an animal's and are no food of one.
    #[test]
    fn a_name_told_no_is_no_food_answered_yes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let kitchen = Kitchen::new(&export).unwrap();
        let (t, [name, vegan, vegetarian]) =
            columns(&export, "food_diet", ["description", "vegan", "vegetarian"]).unwrap();
        let mut n = 0;
        for r in &t.rows {
            let name = text(&r[name]).unwrap();
            let Some(told) = kitchen.told(name) else {
                continue;
            };
            n += 1;
            let yes = |at: usize| text(&r[at]) == Some("yes");
            assert!(!(told.not_vegan && yes(vegan)), "{name}: {told:?}");
            assert!(
                !(told.not_vegetarian && yes(vegetarian)),
                "{name}: {told:?}"
            );
        }
        assert!(n >= 100, "{n} of USDA's names are told no");
        for alias in kitchen.aliases.keys() {
            let foods = kitchen.foods(&kitchen.name(alias).unwrap(), "", None);
            // A name that rules a diet out alone does so too as an ingredient's.
            if let Some(told) = kitchen.told(alias) {
                for f in foods.unwrap() {
                    assert!(!told.not_vegan || f.vegan == "no", "{alias}");
                    assert!(!told.not_vegetarian || f.vegetarian == "no", "{alias}");
                }
            }
        }
        for name in kitchen.animals.keys() {
            assert!(kitchen.told(name).is_some(), "{name}");
        }
        for name in [
            "almond butter",
            "almond milk",
            "apple butter",
            "bacon bits",
            "beef tomatoes",
            "butter beans",
            "butter lettuce",
            "buttermilk biscuits",
            "chicken of the woods",
            "chicken seasoning",
            "chicken-less tenders",
            "chicken-style seitan",
            "cocoa butter",
            "coconut cream",
            "coconut meat",
            "coconut milk",
            "coconut yogurt",
            "crab apples",
            "cream of tartar",
            "cream soda",
            "dairy-free milk",
            "duck sauce",
            "egg replacer",
            "egg substitute",
            "eggplant",
            "fish mint",
            "flax egg",
            "goose berries",
            "hen of the woods",
            "honey mustard",
            "honeydew",
            "king oyster",
            "lamb's lettuce",
            "lobster mushrooms",
            "meatless ground beef",
            "milk or water",
            "nut milk",
            "oat milk",
            "oyster mushrooms",
            "peanut butter",
            "plant-based milk",
            "shea butter",
            "soy chorizo",
            "soy milk",
            "steak fries",
            "steak sauce",
            "tempeh bacon",
            "tofu steaks",
            "turkey tail",
            "vegan butter",
            "vegan egg",
            "vegetable or chicken broth",
            "vegetarian sausages",
            "veggie sausage",
            "water chestnuts",
            "ground meat",
            "vegetable stock",
            "vanilla",
            "stock",
        ] {
            assert_eq!(kitchen.told(name), None, "{name}");
        }
    }

    #[test]
    fn a_total_says_how_many_lines_it_covers() {
        let r = report("@red lentils{1%cup} @garlic{3%cloves} @salt{1%tsp} @garlic{1}");
        let totals: Vec<(&str, usize)> = r
            .totals
            .iter()
            .map(|t| (t.nutrient.as_str(), t.lines))
            .collect();
        assert_eq!(totals, [("energy", 2), ("sugars", 1)]);
        let energy = r.totals[0].amount;
        let expected = 192.0 * 3.58 + 9.0 * 1.49;
        assert!((energy.low - expected).abs() < 1e-9, "{energy:?}");
        assert_eq!(energy.low, energy.high);
        assert!((r.totals[1].amount.low - 0.09).abs() < 1e-12);
        let refs = |src: &str| report(src).lines.len();
        assert_eq!(
            refs("@onion{1%medium}, then @&onion."),
            1,
            "a reference without an amount is its line's, not a line"
        );
        assert_eq!(
            refs("@onion{1%medium}, then @&onion{1%medium}."),
            2,
            "a reference's own amount is a line"
        );
        let onion = report("@onion{1%cup}").totals[0].amount;
        assert!((onion.low - 46.0).abs() < 1e-9 && (onion.high - 64.0).abs() < 1e-9);
    }

    #[test]
    fn amounts_are_shown_to_a_tenth_and_a_range_by_both_ends() {
        assert_eq!(shown(0.0), "0.0");
        assert_eq!(shown(0.04), "<0.1");
        assert_eq!(shown(0.06), "0.1");
        assert_eq!(shown(1168.24), "1168.2");
        let r = |low: f64, high: f64| shown_range(Range { low, high });
        assert_eq!(r(30.499999, 30.500001), "30.5");
        assert_eq!(r(115.0, 160.0), "115.0–160.0");
    }

    #[test]
    fn a_report_lists_the_lines_without_grams() {
        let md = report("---\ntitle: Test\n---\n@salt{1%tsp} and @garlic{1}(chopped).")
            .markdown("x", "From x.");
        assert!(md.starts_with("# Test\n"), "{md}");
        assert!(
            md.contains("\nIngredient lines: 2, with grams: 0.\n"),
            "{md}"
        );
        assert!(
            md.contains("| nutrient | unit | total | lines it covers |\n"),
            "{md}"
        );
        assert!(!md.contains("per serving"), "no servings, no column: {md}");
        assert!(
            md.ends_with(
                "## Lines without grams\n\n\
                 - salt, 1 tsp: its name is no ingredient's alias.\n\
                 - garlic, 1 (chopped): its amount has no unit, and the food has no USDA portion of one whole item.\n"
            ),
            "{md}"
        );
    }

    #[test]
    fn a_report_says_a_bare_count_counts_whole_items() {
        let md = report("@onion{1} and @onion{1}(medium).").markdown("x", "From x.");
        for how in [
            "| 70.0–150.0 | whole items, by USDA's portions `small`; `medium (2-1/2\" dia)`; `large` |",
            "| 110.0 | whole items, by USDA's portion the note names, `medium (2-1/2\" dia)` |",
        ] {
            assert!(md.contains(how), "{how}\n{md}");
        }
        for (how, said) in [
            (
                How::Whole(texts(&["a"])),
                "whole items, by USDA's portion `a`",
            ),
            (
                How::Whole(texts(&["a", "b"])),
                "whole items, by USDA's portions `a`; `b`",
            ),
            (
                How::WholeByNote(texts(&["a"])),
                "whole items, by USDA's portion the note names, `a`",
            ),
            (
                How::WholeByNote(texts(&["a", "b"])),
                "whole items, by USDA's portions the note names, `a`; `b`",
            ),
        ] {
            assert_eq!(how.said(), said);
        }
    }

    #[test]
    fn a_report_says_a_bare_count_counts_in_its_name_s_unit() {
        let md = report("@garlic cloves{2} and @garlic slices{2}.").markdown("x", "From x.");
        for said in [
            "| 6.0 | `clove`, its name's unit: USDA's portions `clove`; `cloves` |",
            "- garlic slices, 2: its name's unit is `slice`, and the food has no USDA portion in it.\n",
        ] {
            assert!(md.contains(said), "{said}\n{md}");
        }
        let by_note = How::Named("slice".into(), Box::new(How::PortionsByNote(texts(&["a"]))));
        assert_eq!(
            by_note.said(),
            "`slice`, its name's unit: USDA's portion the note names, `a`"
        );
    }

    /// Against the export, a bare count by each alias that ends in a count unit's name, or starts
    /// with a size's, counts in that unit: garlic's two, in cloves of 3 g, and eggs' two, in large
    /// ones of 50 g.
    #[test]
    fn an_alias_s_unit_weighs_a_bare_count_in_the_export() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let src = "@garlic cloves{2}, @garlic clove{1}, @large eggs{2} and @large egg{1}.";
        let got: Vec<String> = analyze(src, &export)
            .unwrap()
            .lines
            .iter()
            .map(|l| match &l.grams {
                Ok((g, How::Named(u, _))) => format!("{} {} {u}", l.name, shown_range(*g)),
                other => format!("{} {other:?}", l.name),
            })
            .collect();
        assert_eq!(
            got,
            [
                "garlic cloves 6.0 clove",
                "garlic clove 3.0 clove",
                "large eggs 100.0 large",
                "large egg 50.0 large"
            ]
        );
    }

    /// Against the export, the units step 17 reads: USDA's stick of butter, its extra large and
    /// jumbo eggs and the juice one lemon yields; and a can by its weight, all of it for tomatoes
    /// packed in juice, and for chickpeas and carrots the share USDA's drained can is of the same
    /// can with its liquid.
    #[test]
    fn sticks_sizes_lemons_and_cans_weigh_lines_in_the_export() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        for (src, food, grams) in [
            ("@butter{2%sticks}", 173430, "226.0"),
            ("@eggs{1%extra-large}", 171287, "56.0"),
            ("@eggs{1%jumbo}", 171287, "63.0"),
            ("@lemon juice{1/2%lemon}", 167747, "24.0"),
            ("@potatoes{2%lbs}", 170028, "907.2"),
            ("@tomatoes{1%28-oz can}", 170051, "793.8"),
            ("@chickpeas{1%can}", 173800, "253.0"),
            ("@chickpeas{1%15-oz can}", 173800, "240.1"),
            ("@carrots{1%15-oz can}", 170396, "266.0"),
        ] {
            let l = &analyze(src, &export).unwrap().lines[0];
            assert_eq!(
                the_food(l.foods.clone()).map(|f| f.fdc_id),
                Some(food),
                "{src}"
            );
            let (g, _) = l.grams.as_ref().unwrap_or_else(|e| panic!("{src}: {e:?}"));
            assert_eq!(shown_range(*g), grams, "{src}");
        }
    }

    /// Lines as recipes write them, against the export: a size in a name or a note, a count of whole
    /// items by a unit, a tin, a packed cup, and an amount cooklang reads as text.
    #[test]
    fn a_line_is_read_as_recipes_write_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let grams = |src: &str| {
            let l = analyze(src, &export).unwrap().lines.remove(0);
            l.grams.map(|(g, _)| shown_range(g))
        };
        for (src, want) in [
            ("@small onion{1}", "70.0"),
            ("@medium onion, finely diced{1}", "110.0"),
            ("@onions (medium){2}", "220.0"),
            ("@onion{1}(large, chopped)", "150.0"),
            ("@large egg yolks{2}", "34.0"),
            ("@extra-large eggs, at room temperature{2}", "112.0"),
            // A large one is not an extra large one.
            ("@eggs{1}(large)", "50.0"),
            ("@small cauliflower{1%head}", "265.0"),
            ("@small potatoes{1%lb}", "453.6"),
            ("@large garlic cloves{2}", "6.0"),
            ("@lemon{2%each}", "116.0–168.0"),
            ("@garlic cloves{2%items}", "6.0"),
            ("@small onion{1%each}", "70.0"),
            ("@chickpeas{1%tin}", "253.0"),
            ("@chickpeas{2%tins, drained}", "506.0"),
            ("@tomatoes{1%400g tin}", "400.0"),
            ("@brown sugar{1%cup packed}", "220.0"),
            ("@brown sugar{1%packed cup}", "220.0"),
            ("@onion{1%cup}(finely chopped)", "160.0"),
            ("@sugar{¾%cup}", "150.0"),
            ("@sugar{1½%cup}", "300.0"),
            ("@sugar{2 to 3%cups}", "400.0–600.0"),
        ] {
            assert_eq!(grams(src), Ok(want.to_string()), "{src}");
        }
        for (src, why) in [
            // USDA weighs a red onion whole alone, and an avocado of no size.
            ("@small red onion{1}", NoGrams::NoPortion("small".into())),
            ("@red onion{1}(small)", NoGrams::NoPortion("small".into())),
            ("@red onion{1%small}", NoGrams::NoPortion("small".into())),
            // USDA's own can of tomatoes, 190 g, is not the one recipes mean.
            ("@tomatoes{1%can}", NoGrams::NoPortion("can".into())),
            ("@sugar{1%heaped cup}", NoGrams::Unit("heaped cup".into())),
            ("@sugar{a few%cups}", NoGrams::TextAmount("a few".into())),
        ] {
            assert_eq!(grams(src), Err(why), "{src}");
        }
    }

    /// Each way a recipe writes a number in text, and what is none.
    #[test]
    fn an_amount_in_text_is_read_or_left() {
        for (text, low, high) in [
            ("½", 0.5, 0.5),
            ("1¼", 1.25, 1.25),
            ("2 ⅓", 2.0 + 1.0 / 3.0, 2.0 + 1.0 / 3.0),
            ("1 1/2", 1.5, 1.5),
            ("3/4", 0.75, 0.75),
            ("6 to 7", 6.0, 7.0),
            ("½ to 1", 0.5, 1.0),
            ("1½-2", 1.5, 2.0),
            ("1\u{2013}1½", 1.0, 1.5),
        ] {
            assert_eq!(amount_in(text), Some(Range { low, high }), "{text}");
        }
        for text in [
            "", "to taste", "a few", "1x400", "½½", "3 to 2", "1/0", "inf", "-1", "1e3", "0,5",
            "1+3/4", "about 2",
        ] {
            assert_eq!(amount_in(text), None, "{text}");
        }
    }

    /// A bare count of each ingredient, by its first alias and in its default form, against the
    /// export: one whole item's grams, or none. A unit marked whole or not, or a new ingredient,
    /// changes this list.
    #[test]
    fn a_bare_count_of_each_ingredient_is_weighed_by_its_whole_items() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let export = Export::load(&root).unwrap();
        let (t, [alias, ingredient]) =
            columns(&export, "ingredient_alias", ["alias", "ingredient"]).unwrap();
        let mut first = BTreeMap::new();
        for r in &t.rows {
            if let (Some(a), Some(i)) = (text(&r[alias]), text(&r[ingredient])) {
                first.entry(i.to_string()).or_insert_with(|| a.to_string());
            }
        }
        let src: String = first.values().map(|a| format!("@{a}{{1}} ")).collect();
        let got: Vec<String> = analyze(&src, &export)
            .unwrap()
            .lines
            .iter()
            .map(|l| {
                let i = l.foods.first().map_or("no food", |f| f.ingredient.as_str());
                match &l.grams {
                    Ok((g, _)) => format!("{i} {}", shown_range(*g)),
                    Err(NoGrams::NoWhole) => format!("{i} none"),
                    Err(e) => format!("{i} {e:?}"),
                }
            })
            .collect();
        assert_eq!(
            got,
            [
                "active-dry-yeast none",
                "agar none",
                "agave-syrup none",
                "allspice none",
                "almond-butter none",
                "almond-flour none",
                "almond-paste none",
                "almonds 1.2",
                "ancho-chile 17.0",
                "anise-seed none",
                "apple 101.0–223.0",
                "apple-cider-vinegar none",
                "apple-juice none",
                "apricot-jam none",
                "apricots 35.0",
                "arborio-rice none",
                "arugula none",
                "asparagus none",
                "avocado 201.0",
                "avocado-oil none",
                "baby-carrots 10.0–15.0",
                "bacon none",
                "baking-powder none",
                "baking-soda none",
                "balsamic-vinegar none",
                "banana 81.0–152.0",
                "barbecue-sauce none",
                "basil none",
                "bay-leaf NoNamedPortion(\"leaf\")",
                "beef-broth none",
                "beef-stock none",
                "beer none",
                "beets 82.0",
                "black-beans none",
                "black-eyed-peas none",
                "black-olives 3.2–4.4",
                "black-pepper none",
                "blackberries none",
                "blanched-almonds none",
                "blueberries 1.4",
                "bok-choy 840.0",
                "bread-flour none",
                "brewed-coffee none",
                "broccoli none",
                "brown-rice none",
                "brown-sugar none",
                "brussels-sprouts 19.0",
                "buckwheat-flour none",
                "burger-buns 44.0",
                "butter none",
                "butterhead-lettuce 163.0",
                "buttermilk none",
                "butternut-squash none",
                "cabbage 714.0–1248.0",
                "cake-flour none",
                "cannellini-beans none",
                "canola-oil none",
                "cantaloupe none",
                "capers none",
                "caraway-seeds none",
                "cardamom none",
                "cardamom-pods none",
                "carrot 50.0–72.0",
                "cashew-butter none",
                "cashews none",
                "caster-sugar none",
                "cauliflower 265.0–840.0",
                "cayenne none",
                "celery none",
                "celery-seed none",
                "cheddar none",
                "cherries 8.2",
                "cherry-tomatoes 17.0",
                "chia-seeds none",
                "chicken-broth none",
                "chicken-drumsticks 130.0–133.0",
                "chicken-stock none",
                "chicken-wings none",
                "chickpea-flour none",
                "chickpeas none",
                "chili-powder none",
                "chives none",
                "cilantro none",
                "cinnamon none",
                "cinnamon-sticks NoNamedPortion(\"stick\")",
                "clementine 74.0",
                "cocoa-powder none",
                "coconut-flour none",
                "coconut-meat 397.0",
                "coconut-milk none",
                "coconut-oil none",
                "collards none",
                "cooking-spray none",
                "coriander-seed none",
                "corn-flour none",
                "corn-oil none",
                "corn-tortillas 24.0",
                "cornstarch none",
                "couscous none",
                "cranberries none",
                "cranberry-sauce none",
                "cream-cheese none",
                "cream-of-tartar none",
                "creamed-corn none",
                "creamed-cottage-cheese none",
                "cremini-mushrooms none",
                "crushed-pineapple none",
                "crushed-tomatoes none",
                "cucumber 301.0",
                "cumin none",
                "curry-powder none",
                "daikon 338.0",
                "dark-chocolate-45 none",
                "dark-chocolate-60 none",
                "dark-chocolate-70 none",
                "dark-corn-syrup none",
                "degermed-white-cornmeal none",
                "degermed-yellow-cornmeal none",
                "deglet-noor-dates 7.1",
                "desiccated-coconut none",
                "dill none",
                "dill-pickles 135.0",
                "dill-seed none",
                "dried-currants none",
                "dried-minced-onion none",
                "dried-sage none",
                "dried-tarragon none",
                "dry-bread-crumbs none",
                "dutch-process-cocoa none",
                "edamame none",
                "egg-roll-wrappers 32.0",
                "egg-white 33.0",
                "egg-yolk 17.0",
                "eggplant 458.0–548.0",
                "eggs 38.0–63.0",
                "enchilada-sauce none",
                "english-cucumber OtherShape(None)",
                "espresso-powder none",
                "evaporated-milk none",
                "extra-firm-tofu none",
                "extra-virgin-olive-oil none",
                "fat-free-refried-beans none",
                "fennel-bulb 234.0",
                "fennel-seed none",
                "feta none",
                "figs 40.0–64.0",
                "firm-silken-tofu none",
                "fish-sauce none",
                "flaxseed none",
                "flour none",
                "flour-tortillas 30.0–117.0",
                "french-bread none",
                "fresh-yeast none",
                "gala-apple 157.0–200.0",
                "garlic none",
                "garlic-powder none",
                "gelatin none",
                "ginger none",
                "gold-potato none",
                "graham-crackers 15.0",
                "granny-smith-apple 144.0–206.0",
                "granulated-garlic none",
                "granulated-onion none",
                "grape-tomatoes 9.9",
                "grapes none",
                "grapeseed-oil none",
                "great-northern-beans none",
                "green-beans none",
                "green-bell-pepper 74.0–164.0",
                "green-chili 45.0",
                "green-leaf-lettuce 360.0",
                "green-olives none",
                "green-onion 5.0–25.0",
                "green-plantain 267.0",
                "ground-cloves NoNamedPortion(\"clove\")",
                "ground-flaxseed none",
                "ground-ginger none",
                "gruyere none",
                "half-and-half none",
                "hard-goat-cheese none",
                "hazelnuts 1.4",
                "heavy-cream none",
                "hemp-seeds none",
                "himalayan-salt none",
                "honey none",
                "honeydew none",
                "hot-sauce none",
                "hummus none",
                "ice none",
                "iceberg-lettuce 324.0–755.0",
                "instant-coffee none",
                "instant-nonfat-dry-milk none",
                "instant-yeast none",
                "italian-eggplant OtherShape(None)",
                "jalapeno 14.0",
                "jam none",
                "kale none",
                "ketchup none",
                "kidney-beans none",
                "kirby-cucumber OtherShape(None)",
                "kiwi 69.0",
                "kosher-salt none",
                "leek 89.0",
                "lemon 58.0–84.0",
                "lemon-juice 48.0",
                "lemon-zest none",
                "lentils none",
                "light-corn-syrup none",
                "light-cream none",
                "light-whipping-cream none",
                "lime 67.0",
                "lime-juice 44.0",
                "long-grain-white-rice none",
                "low-sodium-soy-sauce none",
                "lowfat-greek-yogurt none",
                "lowfat-yogurt none",
                "macadamia-nuts NoNamedPortion(\"nut\")",
                "mace none",
                "mango 336.0",
                "maple-syrup none",
                "margarine none",
                "marinara-sauce none",
                "marjoram NoNamedPortion(\"leaf\")",
                "marshmallow-creme none",
                "marshmallows none",
                "mayonnaise none",
                "medium-grain-white-rice none",
                "medjool-dates 24.0",
                "milk none",
                "milk-chocolate none",
                "mini-marshmallows none",
                "miso none",
                "molasses none",
                "monterey-jack none",
                "muenster none",
                "mushrooms 10.0–23.0",
                "mustard-powder none",
                "mustard-seeds none",
                "navel-orange 140.0",
                "navy-beans none",
                "nonfat-dry-milk none",
                "nonfat-greek-yogurt none",
                "nonfat-milk none",
                "nonfat-yogurt none",
                "nutmeg none",
                "oat-milk none",
                "okra none",
                "olive-oil none",
                "one-percent-cottage-cheese none",
                "one-percent-milk none",
                "onion 70.0–150.0",
                "onion-flakes none",
                "onion-powder none",
                "orange 96.0–184.0",
                "orange-bell-pepper none",
                "orange-juice 86.0",
                "orange-zest none",
                "oregano none",
                "orzo none",
                "oyster-mushrooms 15.0–148.0",
                "oyster-sauce none",
                "paprika none",
                "parmesan none",
                "parsley none",
                "parsnips none",
                "part-skim-mozzarella none",
                "part-skim-ricotta none",
                "pasta none",
                "pastry-flour none",
                "peaches 130.0–224.0",
                "peanut-butter none",
                "peanut-oil none",
                "peanuts none",
                "pearl-barley none",
                "pearl-onions OtherShape(None)",
                "pears 148.0–230.0",
                "peas none",
                "pecans none",
                "peppercorns none",
                "peppermint none",
                "persian-cucumber OtherShape(None)",
                "phyllo-dough none",
                "pie-crust 173.0",
                "pine-nuts 0.2",
                "pineapple 905.0",
                "pineapple-juice none",
                "pinto-beans none",
                "pistachios 0.7",
                "pita-bread 28.0–60.0",
                "plum-tomatoes 62.0",
                "plums 66.0",
                "poblano none",
                "pomegranate 282.0",
                "poppy-seeds none",
                "portobello-mushrooms none",
                "potato 92.0–369.0",
                "potato-flour none",
                "poultry-seasoning none",
                "powdered-sugar none",
                "prepared-horseradish none",
                "provolone none",
                "prunes 9.5",
                "puff-pastry none",
                "pumpkin none",
                "pumpkin-pie-spice none",
                "pumpkin-puree none",
                "pumpkin-seeds none",
                "quinoa none",
                "radishes 2.0–9.0",
                "raisins 0.5",
                "ranch-dressing none",
                "raspberries 1.9",
                "red-bell-pepper 74.0–164.0",
                "red-cabbage 567.0–1134.0",
                "red-chili 45.0",
                "red-leaf-lettuce 309.0",
                "red-lentils none",
                "red-onion 197.0",
                "red-pepper-flakes none",
                "red-potato 170.0–369.0",
                "red-wine none",
                "red-wine-vinegar none",
                "refrigerated-pesto none",
                "rhubarb none",
                "rice-flour none",
                "ripe-plantain 270.0",
                "roasted-pumpkin-seeds none",
                "rolled-oats none",
                "romaine-lettuce 626.0",
                "rosemary none",
                "rum none",
                "russet-potato 170.0–369.0",
                "rye-bread none",
                "safflower-oil none",
                "saffron none",
                "salsa none",
                "salsa-verde none",
                "salt none",
                "salted-butter none",
                "sea-salt none",
                "self-rising-flour none",
                "semisoft-goat-cheese none",
                "semisweet-chocolate none",
                "serrano 6.1",
                "sesame-oil none",
                "sesame-seeds none",
                "shallot none",
                "shelf-stable-pesto none",
                "shiitake-mushrooms none",
                "short-grain-white-rice none",
                "shortening none",
                "skin-on-chicken-breast none",
                "skin-on-chicken-thigh none",
                "skinless-chicken-breast none",
                "skinless-chicken-thigh none",
                "soba-noodles none",
                "soft-bread-crumbs none",
                "soft-goat-cheese none",
                "soft-silken-tofu none",
                "sour-cherries none",
                "sour-cream none",
                "sour-pickles 37.0–135.0",
                "soy-sauce none",
                "soybeans none",
                "spearmint none",
                "spinach none",
                "split-peas none",
                "sriracha none",
                "steel-cut-oats none",
                "strawberries 7.0–27.0",
                "sugar none",
                "sun-dried-tomatoes none",
                "sunflower-oil none",
                "sunflower-seeds none",
                "sweet-onion 331.0",
                "sweet-pickle-relish none",
                "sweet-pickles 15.0–35.0",
                "sweet-potato 130.0",
                "sweetened-almond-milk none",
                "sweetened-applesauce none",
                "sweetened-condensed-milk none",
                "sweetened-flaked-coconut none",
                "sweetened-shredded-coconut none",
                "sweetened-soy-milk none",
                "swiss-chard none",
                "swiss-cheese none",
                "taco-seasoning none",
                "tahini none",
                "tamari none",
                "tapioca-starch none",
                "teff none",
                "tempeh none",
                "thyme none",
                "thyme-sprigs NoNamedPortion(\"sprig\")",
                "toasted-coconut none",
                "toasted-pecans none",
                "tofu none",
                "tomatillo 34.0",
                "tomato 91.0–182.0",
                "tomato-paste none",
                "tomato-puree none",
                "tomato-sauce none",
                "tortilla-chips none",
                "traditional-refried-beans none",
                "turbinado-sugar none",
                "turmeric none",
                "turnips 61.0–183.0",
                "two-percent-cottage-cheese none",
                "two-percent-milk none",
                "unbleached-flour none",
                "unsweetened-almond-milk none",
                "unsweetened-applesauce none",
                "unsweetened-chocolate none",
                "unsweetened-soy-milk none",
                "vanilla none",
                "vegetable-broth none",
                "vegetable-oil none",
                "vegetarian-refried-beans none",
                "vodka none",
                "walnuts none",
                "water none",
                "watercress none",
                "watermelon none",
                "wheat-germ none",
                "whiskey none",
                "white-beans none",
                "white-bread none",
                "white-chocolate none",
                "white-corn 73.0–143.0",
                "white-cornmeal none",
                "white-masa-harina none",
                "white-onion none",
                "white-pepper none",
                "white-vinegar none",
                "white-wine none",
                "whole-cloves NoNamedPortion(\"clove\")",
                "whole-dry-milk none",
                "whole-milk-greek-yogurt none",
                "whole-milk-mozzarella none",
                "whole-milk-ricotta none",
                "whole-milk-yogurt none",
                "whole-wheat-bread none",
                "whole-wheat-flour none",
                "whole-wheat-pasta none",
                "whole-wheat-pastry-flour none",
                "wonton-wrappers 8.0",
                "worcestershire-sauce none",
                "yellow-bell-pepper 186.0",
                "yellow-corn 73.0–143.0",
                "yellow-cornmeal none",
                "yellow-masa-harina none",
                "yellow-mustard none",
                "yellow-onion 143.0",
                "yellow-squash none",
                "zucchini 118.0–323.0",
            ]
        );
    }

    #[test]
    fn a_recipe_record_parses_without_warnings() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let names = recipe_names(&root).unwrap();
        assert!(!names.is_empty());
        for name in names {
            let path = format!("{RECIPES_DIR}/{name}.cook");
            let text = fs::read_to_string(root.join(&path)).unwrap();
            assert_eq!(check_record(&text), Ok(()), "{path}");
        }
        let head = "---\ntitle: Soup\nservings: 2\n---\n";
        assert_eq!(check_record(&format!("{head}@a{{1%cup}}.")), Ok(()));
        let refused = |text: &str, why: &str| {
            let err = check_record(text).expect_err(why);
            assert!(err.contains(why), "{err:?} does not say {why:?}");
        };
        refused("---\nservings: 2\n---\n@a{1%cup}.", "no title");
        refused("---\ntitle: Soup\n---\n@a{1%cup}.", "servings is None");
        refused(
            "---\ntitle: Soup\nservings: some\n---\n",
            "Unsupported value for key: 'servings'",
        );
        refused(
            &format!("{head}@a{{1%cup}} and @&a{{1}}."),
            "cooklang warns",
        );
        refused(
            &format!("{head}@a{{1}}(x) and @&a{{1}}(y)."),
            "Note not allowed",
        );
        let dir = std::env::temp_dir().join(format!("vbci-recipes-{}", std::process::id()));
        fs::create_dir_all(dir.join(RECIPES_DIR)).unwrap();
        fs::write(dir.join(RECIPES_DIR).join("soup.txt"), "").unwrap();
        let err = recipe_names(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(err, "recipes/soup.txt is not a .cook file");
    }

    #[test]
    fn the_recipe_reports_are_current() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let reports = reports(&root).unwrap();
        for (path, text) in &reports {
            let written = fs::read_to_string(root.join(path)).unwrap_or_default();
            assert!(
                written == *text,
                "{path} is not what crates/core writes: run `cargo run -p balaena-warehouse -- recipes`"
            );
        }
        let mut written: Vec<String> = fs::read_dir(root.join(REPORTS_DIR))
            .unwrap()
            .map(|e| format!("{REPORTS_DIR}/{}", e.unwrap().file_name().to_string_lossy()))
            .collect();
        written.sort();
        let expected: Vec<&String> = reports.iter().map(|(p, _)| p).collect();
        assert_eq!(
            written.iter().collect::<Vec<_>>(),
            expected,
            "a report without its recipe"
        );
    }
}
