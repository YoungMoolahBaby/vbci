//! The mass and volume units a recipe and USDA's portion text are read with: cooklang's bundled
//! units, and spellings of them that public recipes use and cooklang does not know.

use cooklang::convert::units_file::{Extend, ExtendUnitEntry, Precedence};
use cooklang::convert::{Converter, UnitsFile};

/// Each spelling added, with cooklang's symbol for the unit it spells: plurals of its symbols. Of
/// the 13,858 lines of the public recipes docs/prior-art.md measures, 71 give `lbs`, 5 `tbsps` and
/// 4 `qts` (2026-12-24).
pub const SPELLINGS: [(&str, &str); 3] = [("lbs", "lb"), ("qts", "qt"), ("tbsps", "tbsp")];

/// cooklang's bundled units with `SPELLINGS`.
pub fn converter() -> Converter {
    let units = SPELLINGS
        .iter()
        .map(|(spelling, symbol)| {
            let entry = ExtendUnitEntry {
                aliases: Some(vec![(*spelling).into()]),
                ..ExtendUnitEntry::default()
            };
            (symbol.to_string(), entry)
        })
        .collect();
    let spellings = UnitsFile {
        default_system: None,
        si: None,
        fractions: None,
        extend: Some(Extend {
            precedence: Precedence::After,
            units,
        }),
        quantity: Vec::new(),
    };
    Converter::builder()
        .with_units_file(UnitsFile::bundled())
        .and_then(|b| b.with_units_file(spellings))
        .and_then(|b| b.finish())
        .expect("cooklang's bundled units take the spellings, as a test holds")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each spelling is the unit its symbol names, by the same symbol first and the same ratio, and
    /// cooklang does not know it by itself: once it does, it goes from the list.
    #[test]
    fn each_spelling_added_is_a_unit_cooklang_knows_by_another_name() {
        let (ours, bundled) = (converter(), Converter::bundled());
        for (spelling, symbol) in SPELLINGS {
            let (added, unit) = (ours.find_unit(spelling), bundled.find_unit(symbol));
            let (added, unit) = (added.unwrap(), unit.unwrap());
            assert_eq!(added.symbol(), unit.symbol(), "{spelling}");
            assert_eq!(added.ratio, unit.ratio, "{spelling}");
            assert!(bundled.find_unit(spelling).is_none(), "{spelling}");
        }
        assert_eq!(ours.unit_count(), bundled.unit_count());
    }
}
