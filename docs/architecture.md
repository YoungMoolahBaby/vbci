# Architecture

How VBCI's records, code and checks fit together, the rules that keep them honest, and the plan
for what comes next. Every rule below names what holds it, and a rule nothing holds says so. The
design follows [tentzhen's](https://github.com/via-balaena/tentzhen/blob/main/docs/architecture.md):
records are the system of record, typed loaders refuse what they don't know, a warehouse is rebuilt
from them, and readers read only its last layer.

## Where it is headed

Jon, 2026-10-11: at its peak, a farm/greenhouse/hydroponic/aeroponic farm-to-table vegan/vegetarian
app, and "a very data engineering oriented app". (Jon wrote "aquaponic" and corrected it to
"aeroponic" on 2026-10-16.) The foundation comes first: reference data about foods, ingredients,
recipes and diets, rebuilt from pinned sources and reviewed records.

Jon, 2026-12-25: "work up via diamonding the foundation". Each layer is made solid, with a passing
test, before the next is built on it, from the bottom: the USDA foods the ingredients link to, then
the names that find them, then how a recipe's line is read, then what a recipe is told. Step 21 is
the first layer's, step 22 the second's and step 23 the third's; steps 24 and 25 are the fourth's.

## Two kinds of data

- **Reference data:** USDA FoodData Central, and the project's own ingredients, aliases, diet
  exceptions and recipes. Public, slow to change, reviewed by pull request: the repo is its system
  of record, and the plan below builds it.
- **Operational data:** a farm's harvests, inventory and orders. Private to each farm and changing
  daily, it does not belong in a public repo. It gets its own design when the app does, and reads
  the reference data.

## Rules

| rule | held by |
|---|---|
| Every dependency is pinned to one version: each crate's own with `=`, and the rest by `Cargo.lock`, which every cargo command in the Quality Gate but `cargo fmt` runs with `--locked`, so a missing or stale lockfile fails the gate. The compiler is pinned to one release by `rust-toolchain.toml`, and every action a workflow uses by commit. | `every_dependency_is_pinned` (what counts as pinned: `what_counts_as_pinned`), `the_gate_builds_with_the_lockfile` (what counts as a cargo command: `what_counts_as_a_cargo_command`), `the_toolchain_is_one_release`, `every_action_is_pinned_by_commit` |
| Code is formatted, clippy finds nothing at `-D warnings`, and the tests pass. | the Quality Gate's steps, in `.github/workflows/quality-gate.yml` |
| The Quality Gate's fetch step runs the binary built by the cargo command that builds its tests, so the tests and the fetch step share one build of DuckDB, and clippy needs one more. | `the_gate_fetches_with_the_binary_its_tests_were_built_with`, on the workflow's text. How many times DuckDB builds is seen in a run's log, not tested here. |
| The Quality Gate's build cache (`target` and cargo's downloads) is saved and restored only under its exact key, a hash of `rust-toolchain.toml`, every `Cargo.toml`, `Cargo.lock` and the gate's workflow. | `the_build_cache_is_restored_only_by_its_exact_key`, on the workflow's text. What GitHub restores is seen in a run's log, not tested here. |
| A newer push to a pull request cancels the Quality Gate's older run on it; a run on `main`, or one started by hand, is a concurrency group of its own, so no other run cancels it or holds it back. | `a_newer_push_cancels_only_a_pull_request_s_older_gate_run`, on the workflow's text. That GitHub runs it so is seen on a pull request, not tested here. |
| This doc names only tests and files that exist, up to its plan. | `the_architecture_doc_names_real_tests_and_files` |
| The project's own data records, in the paths `DATA-LICENSE.md` lists, are CC0, with the legal code in `LICENSE-CC0`; the code and its documentation are MIT OR Apache-2.0. | `the_data_license_covers_every_records_path` holds that list to the records row of the Layers table below, and `license_cc0_is_the_cc0_legal_code` holds the legal code to the text Creative Commons served. That every file in `diet/`, `ingredients/`, `crops/`, `units/` and `recipes/` is a record is held by each folder's load (`the_diet_folder_holds_its_six_records_and_no_other_file`, `an_ingredient_is_named_by_its_file`, `a_crop_is_named_by_its_file`, `the_units_folder_holds_count_toml_alone`, `a_recipe_record_parses_without_warnings`). That no record the warehouse loads lies outside the listed paths is held by `every_record_the_warehouse_loads_is_under_the_data_license`; for the recipes, which `crates/core` reads, by nothing (`unknown`). |
| Every schema refuses a key it doesn't know. | `a_source_record_refuses_a_key_it_does_not_know`, `a_nutrient_record_refuses_a_key_it_does_not_know`, `a_diet_record_refuses_a_key_or_value_it_does_not_know`, `an_ingredient_file_refuses_a_key_or_value_it_does_not_know` (with `an_ingredient_names_its_organism_or_why_it_has_none` and `an_ingredient_says_what_it_is_made_from` for its `[organism]` and `[origin]` tables), `a_crop_file_refuses_a_key_or_value_it_does_not_know`, `a_count_unit_record_refuses_what_it_does_not_know`, `a_shared_name_may_be_any_of_several_ingredients` and `a_food_without_usda_has_a_name_of_its_own_answers_and_a_reason`, for `sources.toml`, `nutrients.toml`, the five files of `diet/`, each file of `ingredients/` and `crops/`, `units/count.toml`, `names.toml` and `without_usda.toml`, the records so far; and `an_export_is_a_v2_data_package_with_keys_it_knows`, for `export/datapackage.json` as `crates/core` reads it |
| `sources.toml` pins each dataset by its zip's sha256, as 64 lowercase hex digits, and its length; a dataset has an id no other has, names a publisher the record lists, and is fetched over https. It pins each Wikidata item, `Q<digits>` and listed once, by one revision's id, above 0, and the sha256 and length of the content Wikidata stores for that revision; the items come under `[publisher.wikidata]`. A publisher gives its terms, the https page they come from, the day they were read, and the citation it asks for, or none where its terms ask for none (Wikidata's licensing page, read 2026-10-16, asks for none). | `a_dataset_is_pinned_by_a_lowercase_sha256_and_a_length`, `dataset_ids_are_unique_and_plain`, `a_dataset_names_a_publisher_the_record_lists`, `a_dataset_and_its_terms_are_fetched_over_https`, `a_publisher_says_when_its_terms_were_read`, `a_wikidata_item_is_pinned_by_its_revision_s_sha256_and_length`, `a_wikidata_item_is_listed_once_under_wikidata_s_publisher`, `a_publisher_s_citation_is_one_it_asks_for`, `the_sources_record_loads` |
| A zip is used only as pinned: fetching refuses a download whose length or sha256 differs and writes nothing, refuses a cached zip that differs and leaves it as it is, and keeps a good zip in the cache under its sha256; loading refuses a cached zip that differs; extraction refuses a file whose path would climb out of its folder. | `bytes_that_differ_from_the_pin_are_refused`, `a_cached_zip_that_differs_from_its_pin_is_refused`, `a_good_download_is_cached_under_its_sha256`, `loading_refuses_a_cached_zip_that_differs`, `a_member_that_would_extract_outside_its_folder_is_refused`. A download is abandoned after 300 s (`DOWNLOAD_TIMEOUT`); nothing tests that, as it needs the network. The cache is `$VBCI_CACHE`, else `$XDG_CACHE_HOME/vbci`, else `$HOME/.cache/vbci`: `the_cache_follows_the_environment`. |
| A Wikidata revision is used only as pinned: fetching reads it from Wikidata's revisions API, refuses an answer about another item or revision, refuses content whose length or sha256 differs and writes nothing, refuses cached content that differs and leaves it as it is, and keeps good content in the cache under its item, revision and sha256, so a pin with any of the three changed is downloaded and checked again; loading refuses cached content that differs. Every download sends a User-Agent with contact details (`USER_AGENT`), as Wikimedia's User-Agent policy asks; nothing tests that, as it needs the network. | `an_answer_about_another_item_or_revision_is_refused`, `a_wikidata_revision_is_cached_under_its_pin_and_refused_where_it_differs`, `loading_refuses_cached_wikidata_content_that_differs` |
| Bronze holds `sources.toml` as read, every file in each pinned zip with its length and sha256, every CSV in a zip row for row, all text, and each pinned Wikidata revision's content with its pin; each bronze USDA row names the zip and the file it came from. A CSV whose name would not make a plain table name is refused, not renamed. | `the_sources_record_is_in_bronze_as_read`; `every_file_in_the_pinned_zips_is_in_bronze_with_its_sha256`; `every_csv_in_the_pinned_zips_is_in_bronze_row_for_row`, which counts each CSV's records apart from DuckDB (`what_counts_as_a_csv_record`); `every_pinned_wikidata_revision_is_in_bronze_as_pinned`; `every_usda_row_traces_to_the_bytes_it_came_from`; `what_counts_as_a_csv_table` |
| SR Legacy's bronze row counts equal USDA's own count of them, `all_downloaded_table_record_counts.csv`. | `the_sr_legacy_row_counts_equal_usda_s_own` |
| `nutrients.toml` gives each nutrient a plain key no other has, a name, the unit USDA writes, and its USDA codes as text, digits or digits, a point and digits, each code in one nutrient only. | `a_code_is_written_as_usda_writes_it`, `a_code_belongs_to_one_nutrient`, `nutrient_keys_are_unique_and_plain`, `the_nutrients_record_loads` |
| Silver holds every SR Legacy and Foundation food, meat included, and each of their nutrient rows is kept or rejected with its reason, never both: no amount; a nutrient its dataset's `nutrient.csv` lacks; a repeat of an earlier row for the same food and nutrient with the same amount (the earliest by id is kept); or a disagreement with another such row (all are rejected, so the food has no value rather than a guess). | `silver_holds_every_sr_legacy_and_foundation_food`, `every_food_nutrient_row_in_scope_is_kept_or_rejected`, and on rows written for the purpose, `silver_keeps_a_row_or_rejects_it_with_its_reason` |
| Silver's keys refuse a second food with one fdc_id, a food in no category of its dataset or of another data type, an amount for a nutrient its dataset lacks, a second amount for one food and nutrient, a code in two nutrients, a rejection with no reason, a crop harvested in a state other than raw or dry, a count unit that says neither that it is whole nor that it is not, and one that is a size but not whole, or a pack and whole. | `the_database_refuses_what_silver_s_keys_refuse`, with an accepted control beside each |
| A nutrient's codes are matched exactly as written, never rounded, and a food's value comes from the first code it has a value for. A code some dataset's `nutrient.csv` lacks, or has with another unit, stops the load. | `codes_are_matched_exactly_not_rounded`, `the_first_listed_code_with_a_value_is_used`, `a_nutrient_code_usda_does_not_have_is_refused`, `a_nutrient_whose_unit_differs_is_refused` |
| Every silver row names a dataset in `bronze.usda_zip`, a record in `bronze.record`, or, for a Wikidata statement, an item in `bronze.wikidata_revision`; and each kept nutrient row and portion names the bronze row it came from. | `every_silver_row_traces_to_the_bytes_it_came_from`: DuckDB refuses foreign keys across schemas, so a test holds this link |
| `docs/coverage.md`, `docs/diet.md`, `docs/ingredients.md`, `docs/crops.md`, `docs/portions.md` and `docs/data-catalogue.md` are what the warehouse writes, and every table and view says what it is. | `the_coverage_report_is_current`, `the_diet_report_is_current`, `the_ingredients_report_is_current`, `the_crops_report_is_current`, `the_portions_report_is_current`, `the_catalogue_is_current`, `every_table_and_view_says_what_it_is` |
| `diet/` holds six records and no other file: each USDA category's class, the groups of the organisms Foundation foods record, naming rules within a category, exceptions for single foods, the names of foods from animals that recipes write, and what to check in foods left unknown, with what a few makes of some answered yes hold. A rule or exception gives an answer and a reason; each category, organism, rule and exception is listed once; an organism is named by its NCBI id. | `the_diet_folder_holds_its_six_records_and_no_other_file`, `a_rule_or_exception_gives_an_answer_and_a_reason`, `diet_records_list_each_thing_once`, `a_taxon_is_named_by_its_ncbi_id` |
| Each food has a vegan and a vegetarian answer, yes, no or unknown, from the first that applies: an exception for it, a naming rule within its category, an animal organism (not vegan; and vegetarian unknown in a plant category), its category's class. Each answer names what decided it. | `every_food_has_an_answer_for_each_diet`, `the_diet_fixtures_hold`, and on rows written for the purpose, `each_food_s_answers_come_from_the_first_layer_that_applies` |
| The load stops on a category with no class, a class for a category no dataset has, an organism `diet/taxa.toml` lacks, a rule naming a category with no class or matching no food, a food two rules match, and an exception or a check whose name is not USDA's or whose food silver lacks. | `the_load_refuses_what_the_diet_records_rule_out` |
| A plant category's food whose USDA name hides an animal ingredient is answered as its category says. | nothing: `unknown`. The answer's basis says it came from the category, and `docs/diet.md` says so. |
| An ingredient is a file `ingredients/<id>.toml`, its id lowercase letters and digits joined by hyphens; it has a name, at least one alias, and at least one form, one food per state; an alias is lowercase with single spaces and names one ingredient; a Wikidata item is `Q<digits>`. | `an_ingredient_is_named_by_its_file`, `an_alias_is_plain_and_names_one_ingredient`, `an_ingredient_has_one_food_per_state`, `a_wikidata_item_is_q_and_digits`, `the_ingredients_on_disk_load` |
| An alias is another name for its ingredient's foods, not for a near one: a name USDA gives a food of its own (Foundation's "Spinach, baby", "Onions, yellow, raw", "Oil, olive, extra virgin") belongs to an ingredient of its own. Each word of an alias is in USDA's name for one of its ingredient's foods, or the test lists it with why it names the same food. | that a listed reason is right, nothing: review; that an alias with a word USDA does not use has one, `each_word_of_an_alias_is_usda_s_or_has_a_reason` |
| An ingredient can list, in `unclear_if`, words for how a food is prepared that leave unclear which food its name means: "chopped" tomatoes, sold so in cans and cut so fresh. Only a word a name is read past can be one. Where USDA has a food whose name holds an alias, such a word and little else, which the ingredient links no form to, the ingredient lists the word, or the test does with a reason. | `an_ingredient_lists_each_unclear_word_once`, `the_load_refuses_an_unclear_word_no_name_is_read_past`, `a_word_a_name_is_read_past_makes_no_other_food_or_has_a_reason` |
| Each form links a food in the pinned release by its fdc_id, with USDA's name for it word for word; the first form is the default. A form's FoodOn ids are derived from USDA's data, never typed. | `the_load_refuses_a_form_that_is_not_usda_s`, `every_ingredient_form_names_a_food_in_the_pinned_release`, and on rows written for the purpose, `foodon_ids_are_derived_and_candidates_are_names_not_yet_aliases` |
| A canned form whose food USDA weighs drained can name the same food with its liquid, `undrained`, by its fdc_id and USDA's name for it. Only a canned form can, the two foods differ, and the load stops unless each has one portion in a can. That the two are the same can is a review's to see. | `only_a_canned_form_names_another_food_undrained`, `the_load_refuses_an_undrained_food_that_does_not_fit`; that the two are one can, nothing: review |
| A form can list, in `if_named`, portions of its USDA food that measure it in another shape than recipes mean by its name, by their text word for word: heavy cream's "cup, whipped", walnuts' cup in the shell. Such a portion weighs a line only where the words beside the line's unit, or its note's, as one run in their order, are in its text. The load stops on a text that is no portion of the food whose unit is read, and on a form left with no other portion. Which portions are listed is a review's choice. | `a_form_lists_each_portion_to_name_once`, `the_load_refuses_a_portion_to_name_that_does_not_fit`, `a_portion_to_name_weighs_only_a_line_that_names_it`; which are listed, nothing: review |
| A form whose USDA food is it in another grain, cut or size lists, in `only_portions`, the portions of that food that weigh it all the same, by their text word for word: kosher salt, linked to table salt, lists none, and black peppercorns list pepper's "tsp, whole". The food's other portions weigh none of its lines (`gold.ingredient_form_not_by`), and the line says why; a weight the line gives still counts, and the food's diet answer and nutrients are the form's. The load stops on a text that is no portion of the food whose unit is read, and on a list that leaves none out; a form has this list or `if_named`, not both. Which foods are so linked is a review's choice. | `a_form_lists_each_portion_that_alone_weighs_it_once`, `the_load_refuses_a_list_of_portions_that_does_not_fit`, `a_portion_of_another_shape_weighs_no_line`; which are so linked, nothing: review |
| The mass and volume units a recipe and USDA's portions are read with are cooklang's bundled units, with the spellings `crates/core/src/units.rs` adds: `lbs`, `qts` and `tbsps`. A spelling cooklang comes to know goes from the list. | `each_spelling_added_is_a_unit_cooklang_knows_by_another_name` |
| Files are checked out with LF on every system, as `.gitattributes` says: the tests compare files byte for byte. | nothing tests it: seen on 2026-12-24, when a clone on Windows with `core.autocrlf=true` failed 6 of the tests that need no database, and with `.gitattributes` had LF throughout |
| An ingredient names its organism in an `[organism]` table, read from one place: a Foundation food, by its fdc_id and USDA's name for it; a Wikidata item `sources.toml` pins; or none, saying why. Each but none gives a taxon, written `NCBITaxon_<digits>` as `diet/taxa.toml` writes one, and a description goes with an fdc_id alone (decided with Jon, 2026-10-16: USDA first, Wikidata where USDA has none). | `an_ingredient_names_its_organism_or_why_it_has_none`, `an_organism_is_named_by_its_ncbi_id` |
| A Foundation food's organism is the "NCBI Taxon" USDA's data gives it, once however often USDA repeats it. A Wikidata item's is its own P685 (NCBI taxonomy ID), else the P685 of the one pinned item its P1582 (natural product of taxon) names, one step only; a deprecated statement is not read, and two read statements of a property, or one with no value, are refused. | `each_ingredient_s_organism_is_read_from_its_source`, `an_item_s_taxon_is_its_own_p685_else_its_product_of_s`, `an_item_whose_taxon_is_not_one_value_is_refused`, `statements_are_read_as_wikidata_writes_them` |
| The load stops on an organism its source does not give: a food named by other than USDA's name, one USDA's data records no NCBI Taxon for or another one for, a food not in the pinned release; a Wikidata item that is not pinned or gives another taxon; and on a pinned item no ingredient's or crop's organism reads, or pinned content that is another item's. | `the_load_refuses_an_organism_its_source_does_not_give`, and on the pinned data, `the_red_lentil_soup_s_organisms_are_read_from_their_sources` |
| Which Foundation food or Wikidata item an ingredient's organism is read from is a review's choice: red lentils read "Lentils, dry" and tofu a soy milk, as Foundation foods have neither of their own; parmesan reads its own Foundation food, whose NCBI Taxon is the cow's. Many ingredients can share one organism, and one organism can be several crops (USDA gives broccoli, kale and collards one taxon), so an organism does not say which ingredient a crop is. | nothing: review. `docs/ingredients.md` shows each ingredient's organism and where it was read from. That USDA gives the three crops one taxon: `one_organism_can_be_several_crops`. |
| An ingredient says in an `[origin]` table what it is made from: `harvested = true`, for a food as harvested, made from nothing; `made_from`, the ids of the ingredients it is made from, each once; or `none`, saying why, where what it is made from is no ingredient (decided 2026-10-17, Jon: "your call": the record says, and a review decides). `harvested` is never false. | `an_ingredient_says_what_it_is_made_from` |
| Each ingredient an ingredient is made from is in `ingredients/`, and has its organism where it has one; none leads back to it, directly or through others; a harvested ingredient has an organism. | `what_an_ingredient_is_made_from_is_there_shares_its_organism_and_leads_elsewhere`; silver's keys hold only that each is an ingredient and not the ingredient itself, `each_ingredient_s_origin_is_loaded_and_its_keys_hold` |
| Whether an ingredient is harvested, and what it is made from, is a review's choice, by this line: peeling or trimming what is picked, dug, cut or threshed leaves it as harvested (a lemon, whose USDA food is "Lemons, raw, without peel"); eggs as laid and milk as drawn are harvested too (from step 16); milling (hulling, dehulling and splitting among it), pressing, juicing, curdling or churning makes another food; cooking, canning, freezing, drying, pasteurizing or fortifying one ingredient gives a state of its forms. So red lentils, sold with the seed coat taken off (as reported, `docs/prior-art.md`), are made from lentils; olive oil, pressed from olives as picked, and brown rice, hulled from paddy rice, name none, as USDA has no food for either as harvested. An alias is not held to the line: cumin's "ground cumin" names the seed's food. | nothing: review. `docs/ingredients.md` shows each ingredient's origin. |
| A crop is a file `crops/<id>.toml`, its id as an ingredient's is; it has a name, the Wikidata item of its organism (`Q<digits>`) with the NCBI Taxonomy id (`NCBITaxon_<digits>`) and the scientific name that item gives, and the ingredient it yields, by its id, with the state it is harvested in, raw or dry. | `a_good_crop_loads`, `a_crop_is_named_by_its_file`, `a_crop_names_its_organism_and_its_ingredient_by_their_ids`, `a_crop_is_harvested_raw_or_dry`, `the_crops_on_disk_load` |
| A crop's organism is its item's own P685, and its scientific name the item's own P225, each one statement. It is its ingredient's organism, or one step below it: the item's one P171 (parent taxon) names a pinned item whose own P685 is the ingredient's organism (decided 2026-10-16, Jon: "your call": Wikidata's parent taxon, not NCBI's dump, as the export is CC0 whole). | `a_crop_s_item_gives_its_own_taxon_and_its_parent_s`, `each_crop_s_organism_is_its_ingredient_s_or_one_step_below` |
| The load stops on a crop whose item is not pinned, gives another taxon or name, or lacks either; whose ingredient is not in `ingredients/`, has no organism, is not harvested, or has no form in the crop's state; and whose organism is neither its ingredient's nor one step below it: a parent taxon with another organism, two steps down, no parent taxon, or one not pinned. | `the_load_refuses_a_crop_its_organism_does_not_fit`, and on the pinned data, `the_crops_read_their_organisms_from_their_items` |
| Which ingredient a crop yields, and in which state, is a review's choice; several crops can yield one ingredient. | nothing: review. `docs/crops.md` shows each crop, what it yields and how its organism stands to its ingredient's. |
| An alias candidate is a name USDA's data gives a linked food (an SR Legacy common name, or a name in the parentheses of USDA's name, less notes such as "Includes foods for ...") that no ingredient lists; it stays unknown until a person reviews it into an ingredient's aliases. | `alias_candidates_come_from_usda_s_names`, `foodon_ids_are_derived_and_candidates_are_names_not_yet_aliases` |
| `units/` holds `units/count.toml` and no other file: count units, each with a key no other has and the names it may be written with, lowercase with single spaces, each naming one unit. A count unit has no grams of its own. `whole = true` marks a unit one of which is one whole item of a food, and leaving the key out says it is not; `whole = false` is refused. Which units are whole is a review's choice (decided 2026-10-17): head, each, small, medium, large and fruit, and from step 17 extra large, jumbo and lemon. `size = true` marks a whole unit that is a size, and `pack = true` a pack whose label gives a weight, which is never whole; which units are either is a review's choice too. The load stops on a count unit's name that cooklang's bundled units know. | `the_units_folder_holds_count_toml_alone`, `a_count_unit_record_refuses_what_it_does_not_know`, `a_count_unit_is_found_by_its_names`, `a_count_unit_is_whole_where_its_record_says_so`, `a_count_unit_is_a_size_or_a_pack_where_its_record_says_so`, `a_count_unit_may_not_be_a_unit_cooklang_knows`, `the_load_refuses_a_count_unit_cooklang_knows` |
| Every portion of a silver food is kept or rejected with its reason (an amount or gram weight not above 0), and each kept portion's unit is read from its text or listed in `docs/portions.md` by its leading phrase, never guessed. The text is its measure unit's name, or its modifier where its measure unit is "undetermined", as all of SR Legacy's are; its unit is the longest run of its leading phrase's first words that is a mass or volume unit cooklang's bundled units know, or a count unit. A unit later in the text is not the portion's. | `every_portion_is_read_or_listed`, `what_a_portion_s_unit_is_read_as`, `what_a_portion_s_unit_is_not_read_as`, `the_longest_run_that_names_a_unit_wins`, `fluid_ounce_portions_are_read_as_volume`, and on rows written for the purpose, `each_portion_s_unit_is_read_or_listed` |
| A portion in a mass unit whose grams differ from what the unit defines by more than 2% is kept as USDA gives it and listed in `docs/portions.md`. | on rows written for the purpose, `each_portion_s_unit_is_read_or_listed` |
| Each food an ingredient links to gives its energy, protein, fat and carbohydrate, and its energy is what the three give at 4, 9 and 4 kcal a gram, less up to all its fiber's, within a fifth or 15 kcal, or the test lists its form with a reason. | `each_linked_food_gives_its_energy_and_what_gives_it`, `a_linked_food_s_energy_agrees_with_what_gives_it_or_has_a_reason` |
| Each portion USDA gives a linked food is read, or the test lists its phrase with a reason. Those in cups and spoons that count without being named agree within a quarter, or the test lists the form with a reason; a smaller size is lighter than a larger one. | `each_portion_of_a_linked_food_is_read_or_has_a_reason`, `a_linked_food_s_cups_and_spoons_agree_or_have_a_reason`, `a_linked_food_s_sizes_are_in_order_and_its_ounces_are_ounces` |
| Each portion in a pack that weighs a line by USDA's own pack gives the pack's size in USDA's text, or the test lists its form with why it is the pack recipes mean. | `a_linked_food_s_pack_gives_its_size_or_has_a_reason` |
| `export/datapackage.json` is what the warehouse writes: a Frictionless Data Package, version 2, of the gold views `EXPORTED` lists in `crates/warehouse/src/export.rs`, each a table resource with every column of its view, the view's and its columns' comments as descriptions, its rows inline as arrays, its columns' names first, then a row per line in primary-key order; and `_lineage`, the sha256 of each zip, Wikidata revision and record file the warehouse loaded. `crates/core` reads every value back equal to gold's. | `the_export_is_current`, `the_export_reads_back_as_gold`, and on views and text written for the purpose, `a_view_is_written_as_its_columns_names_then_a_row_per_line_in_key_order`, `the_rows_take_their_placeholder_s_place_a_step_past_its_line`, `a_column_of_a_type_the_export_does_not_write_is_refused` and `what_json_cannot_hold_or_gold_lacks_is_refused`. That the file conforms to the version 2 profile was seen on 2026-10-12 with the profile's JSON Schema and with frictionless-py 5.20.0, which checked its rows, keys and foreign keys; that check is not in the repo. |
| The export is licensed CC0-1.0 whole, and is not written while a publisher in `sources.toml` licenses its data otherwise. | `the_export_is_written_only_while_every_publisher_s_license_is_cc0` |
| `crates/core` reads the export into typed tables, and refuses one that is not a version 2 Data Package with the keys it knows, each once, a resource that is not a table or is listed twice, a field whose name another field of its resource has, or rows that break what the descriptor says: a first row that is not the fields' names, a value that is neither of its field's type nor null, a primary key repeated or null, a foreign key whose values are not all present and found in the table it names, or one that refers to fields other than that table's primary key. | `an_export_is_a_v2_data_package_with_keys_it_knows`, `each_row_has_a_value_of_its_field_s_type_in_each_field`, `a_primary_key_is_unique_and_never_null`, `a_foreign_key_finds_its_row`, `the_export_loads` |
| A recipe line's food is the ingredient one of whose aliases is its name, lowercased with single spaces, or is in its name beside nothing but words for its size, its state and how it is prepared, before the alias or after a comma or in parentheses, where "and" and "optional" may stand too ("dried oregano", "garlic, finely minced"), and, after a comma or in parentheses, amounts and the words of `END_WORDS` for what is done to it, how it is cut and what it is for ("potatoes, cut into 1-inch pieces", "cilantro (for garnish)"); in the form of that state, else of the one its note names in whole words ("as sold" for `as_sold`; "fresh" for raw, "dried" for dry and "tinned" for canned), else, for a line in cans, in its canned form where it has one, else in its default form. A name with any other word, a state the ingredient has no form in, or a note naming two, gives the line no food. So does a word that leaves the food unclear, until the line gives one of the ingredient's several forms, by a state or in cans: a word in its `unclear_if`, or one for a cut where its default form is dry ("chopped thyme"); and "drained", in the name's end or the note, where it has a canned form and the line is not in cans. The states a note can name are the records' own. | `a_line_s_food_is_its_alias_s_ingredient_in_the_note_s_state`, `a_name_s_first_word_may_name_its_state`, `a_name_is_read_past_how_its_food_is_prepared`, `a_name_whose_word_leaves_its_food_unclear_finds_none`, `a_line_in_cans_is_of_the_canned_form`, `a_note_names_the_states_the_records_have` |
| A line whose words leave open which of an ingredient's foods it is still has the diet answer its forms share, else unknown, with no food and no grams: past a word of `SAME_DIET_WORDS` before the name, which leaves what the food is made of as it is ("toasted almonds"); and, only for a food as harvested, past a word that leaves it unclear ("diced tomatoes"), or in a state its record lacks that adds nothing: raw, frozen or cooked. A made food in another state, "fresh pasta", and one dried, canned or roasted that no record has so, may hold something else, and stay unanswered. No word a name is read past is a food's name. | `a_word_that_adds_nothing_leaves_the_diet_answer`, `no_word_a_name_is_read_past_is_a_food`; that a word adds nothing, nothing: review |
| A linked food whose USDA name says it is sweetened is not answered yes, as sugar is unknown. | `a_food_named_as_sweetened_is_not_answered_yes` |
| A name recipes use for any of several ingredients, such as "oil" or "coriander", is in `names.toml` with each it may mean: two or more, each in `ingredients/`, and the name in one entry and no ingredient's alias. A line so named is read as every one of them, in the state it gives, and has no food unless each has that state; where a word in its name says it is cut, one dry by default is left out, unless all are. Its diet answer is the one they share, else unknown. Its grams are the range over those USDA has a portion for the line of, and the report says what each gives; where one's portion is of another shape (`only_portions`, above), the line has none. A nutrient's total takes the range over all of them, where each has a value. That an entry lists every food commonly meant is a review's to see. | `a_shared_name_may_be_any_of_several_ingredients`, `the_shared_names_on_disk_load`, `a_shared_name_s_foods_share_their_diets_or_have_a_reason`, `a_shared_name_is_each_food_it_may_mean`, `a_shared_name_answers_where_its_foods_agree` |
| A name that gives a choice, "parsley or cilantro" or "honey, molasses, or maple syrup", is read as each food it names, and has none unless each side has one. The end of the last name finishes one before it where that is a name: "lemon or lime juice" is two juices. Else a side beside a longer name may be cut short, as "cashew" is in "cashew or almond butter", "lime" in "lemon juice or lime" and "cream" in "coconut milk or cream", and the line has no food and says so; unless it is a plural, ends as the other does, or is or ends in a name `complete` lists in `names.toml`, and the two make no other food's name. A word for a size, a state or how it is prepared is of the sides after it too, up to one with its own. The line's diet answer is the one its foods share, else unknown; its grams are the range over its sides, and none where one side has none. Which names are complete is a review's to see. | `a_name_that_gives_a_choice_is_each_food_it_names`, `a_choice_has_grams_where_each_side_has`, `a_complete_name_starts_no_other_or_has_a_reason`, `a_shared_name_may_be_any_of_several_ingredients`; which are complete, nothing: review |
| An alias of two or more words whose last word is a count unit's name counts in that unit, unless the unit is of whole items and the word is itself an ingredient's alias, as in "green onion", and one whose first words are a size's name, such as "large eggs", in that size (`gold.ingredient_alias_unit`), and `docs/ingredients.md` shows the unit beside it. Whether an alias reads so is a review's to see: "celery rib with leaves" would count leaves. | `an_alias_ending_in_a_count_unit_s_name_counts_in_it`, and `the_ingredients_report_is_current` for the report |
| A line's grams are the range of what the data gives, never one picked from it (decided with Jon, 2026-10-12), less the portions its form lists to be named (`if_named`, above): for a mass unit, by its definition in cooklang's bundled units; for a volume or count unit, read as a portion's unit is, by the food's USDA portions in it, or, where they disagree and the note's words, as one run in their order, are in some of their texts and not all, by those; for a volume unit the food has no portion in, by grams per millilitre from its portions in other volume units; for no unit, where the line's name is an alias ending in a count unit's name, in that unit, by the food's portions in it as for a count unit, and otherwise as whole items (both decided 2026-10-17), by the food's USDA portions in the count units marked whole, or, where they disagree and the note's words, as one run in their order, are in some of their texts and not all, by those. Words beside a unit's name in the unit's own text ("cup, chopped", "large slices") choose among portions as the note's do, and before them, and words in its name for how the food is prepared ("sliced almonds") after them; a note of such words alone is read word by word ("finely chopped"). With no unit, or in `each` where the food has no portion in it, a size in the name or the note is the whole item's, and only a portion of that size weighs the line ("small onion"). A volume or mass unit may have such words beside it with no comma ("cup packed"). An amount cooklang reads as text is read where it is a number with a fraction's sign, or two numbers with "to" or a dash between ("¾", "2 to 3"). A size none of the portions' texts has ("large cloves" of garlic) chooses none, and the line says so. A pack that gives its weight ("28-oz can") weighs the food by it; where USDA weighs the food drained, by the share of it that USDA's drained can is of the same can with its liquid, the form's `undrained` food, or not at all where the form names none. A weight and a pack with a `%` between them, `{15%oz%can}`, are that weight in the pack. A pack with a size or a number that is no weight is not read. A range amount gives a range. A line with no amount, an amount in any other text, a unit that is no mass, volume or count unit, or no portion to use has no grams, and says why. | `each_way_a_line_s_grams_are_reached`, `a_line_is_read_as_recipes_write_it`, `an_amount_in_text_is_read_or_left`, `a_unit_is_read_with_the_words_beside_its_name`, `a_pack_that_gives_its_weight_is_weighed_by_it`, `a_report_says_how_a_unit_s_words_and_a_pack_were_read`, `sticks_sizes_lemons_and_cans_weigh_lines_in_the_export`, `a_line_without_grams_says_why`, `a_report_says_a_bare_count_counts_whole_items`, `a_bare_count_of_each_ingredient_is_weighed_by_its_whole_items`, `a_report_says_a_bare_count_counts_in_its_name_s_unit`, `an_alias_s_unit_weighs_a_bare_count_in_the_export` |
| A nutrient's total is the sum, over the lines with grams whose food has a value for it, of the grams times the food's amount per 100 g, and says how many lines those are. | `a_total_says_how_many_lines_it_covers` |
| A recipe's vegan and vegetarian answers are the weakest of its lines': no if one is, else unknown if one is, else yes; a line with no food is no where its name rules the diet out (next row), else unknown; a recipe with no line is unknown. Each answer names the lines that decided it. | `a_recipe_s_diet_is_its_weakest_line_s` |
| An optional line, one marked `@?` or whose name or note says "optional" and not "not optional", or a reference to one, decides no answer: where it would make the answer weaker, the answer names it as left out. Where every line is optional, each decides. A nutrient's total counts the optional lines, and the report says so. | `an_optional_line_decides_nothing_and_is_named_as_left_out` |
| A recipe cooklang refuses only for a timer it does not read ("2 weeks", "125 °F") is analysed all the same. One with a timer in a unit a food's amount is given in is refused, as it may be a food's. `recipes/` holds neither (below). | `a_timer_cooklang_does_not_read_refuses_no_recipe_but_one_of_food` |
| A line whose name finds no ingredient is not vegan, or not vegetarian, where its name is one or more of those in `diet/names.toml`, each ruling the diet out, beside nothing but that file's `beside` words and those any name is read past, and each side of an "or" gives one. Such a name says no and never yes. It says no of no name USDA gives a food that is answered yes; and where it says no of an ingredient's alias or a shared name, every food so named is answered no, so adding an ingredient never turns a no into unknown. | `a_line_with_no_food_is_told_by_the_animal_in_its_name`, `a_name_told_no_is_no_food_answered_yes`, `a_name_of_an_animal_says_no_alone_and_is_written_as_a_line_s_is_read` |
| A food recipes name that no USDA food VBCI reads is, such as nutritional yeast, is in `without_usda.toml`, by names no ingredient, shared name or animal's name has, with a review's vegan and vegetarian answers and why. A line so named has those answers and no grams, says that no USDA food is it, and adds nothing to a total; in a choice, each side is answered for, and the line's answer is the one they share, else unknown. A name for any of several foods, such as "nuts", is there too, as a `kind`, with the answers true of each. No USDA food's name has every word of one of its names, a kind's apart, or a test lists it with why it is another food. | `a_food_without_usda_has_a_name_of_its_own_answers_and_a_reason`, `a_food_usda_lacks_has_its_answers_and_no_nutrients`, `each_food_usda_lacks_is_found_by_its_names`, `a_food_without_usda_is_no_usda_food_or_has_a_reason`; whether an answer is right, nothing: review |
| An unknown answer says what to check. Each food an ingredient links has a condition in `diet/checks.toml` for each diet it is unknown for, and for no other; so has each food, kind and label of `without_usda.toml`, and each name of `diet/names.toml` that leaves vegetarian unknown. Where a recipe's answer is unknown, its report lists the conditions of the lines that leave it so, each once with every line it is of; those of an optional line are asked if it is used; a choice says which side not to use, or which side to check; and a line VBCI knows nothing of is named as one to ask the label or maker about. The answer stays unknown. | `a_check_says_what_to_check_and_in_which_foods`, `each_linked_food_left_unknown_says_what_to_check`, `an_unknown_answer_says_what_to_check`, `each_name_left_unknown_says_what_to_check`; whether a condition is enough, nothing: review |
| What a few makes of a food hold is said beside its yes, and changes no answer. A note in `diet/checks.toml` is of foods an ingredient links that are yes for both diets, so none has a check too. A recipe's report says it, after what there is to check, once with every line it is of: with the food, where the line may be another too; if it is used, where the line is optional; and of a line whose words leave open which form it is, where one of them has it. A recipe that is no for both diets has none said. | `a_note_says_what_a_few_makes_hold_and_of_which_foods`, `each_note_is_of_a_linked_food_answered_yes`, `a_report_says_what_a_few_makes_hold`, `canned_beans_a_few_makes_of_which_hold_sugar_say_so`; which foods need one, nothing: review |
| A line whose name finds no food and starts with a label, "vegan" or "vegetarian", has the label's answers, where the rest names one food: "vegan butter", and not "vegan butter or butter". | `a_label_answers_for_the_one_food_it_starts` |
| `recipes/` holds only `.cook` files, each parsing with no cooklang error or warning, with a title and a whole number of servings, 1 or more. Each has its report, `docs/recipes/<name>.md`, which is what `crates/core` writes from it and the export, and no report lacks its recipe. A report shows amounts to 0.1, a range by both its ends unless they show the same, and lists the lines without grams. | `a_recipe_record_parses_without_warnings`, `the_recipe_reports_are_current`, `amounts_are_shown_to_a_tenth_and_a_range_by_both_ends`, `a_report_lists_the_lines_without_grams` |
| Parsing records needs no database and no network. | `parsing_records_needs_no_database_or_network` |
| Reading the export and a recipe needs no database: `crates/core` depends on cooklang, serde and serde_json alone. | `reading_the_export_needs_no_database` |
| `vbci`, the command line, takes its data only from the export, which is built into it when it is compiled. `vbci analyze <recipe.cook>` prints the report `crates/core` writes for the recipe, saying it was printed by `vbci analyze`; `vbci search <words>...` prints the ingredients whose aliases or shared names, and the USDA foods whose names, have a word starting with each word given, a shared name marked "(or another)", the foods with the fewest words first, then by fdc_id, and each food's diet answers and the forms that link it; `vbci info` prints the license, the sources, the pinned zips and Wikidata revisions, and each table's rows of the export it carries. It exits with 2 on arguments it does not take (an unknown command, no word to search, an `-n` below 1), and with 1 on a recipe it cannot read or cooklang refuses (but for a timer, above), or a search with no word of letters or digits. | `analyze_prints_the_report_crates_core_writes`, `search_finds_aliases_and_foods_simplest_first`, `info_names_the_zips_and_revisions_the_export_came_from`, `the_cli_refuses_what_it_does_not_know` |
| The command line ships no database: `crates/vbci` depends on `balaena-core` and clap alone. | `the_cli_needs_no_database` |
| On via-balaena/vbci, `main` changes only through a pull request that passes the Quality Gate on a branch up to date with `main`, with signed commits and linear history, and is never force-pushed or deleted. | the `main-protection` ruleset on GitHub, which lists no one who may bypass it, as its settings read on 2026-10-11. Nothing here tests the ruleset. YoungMoolahBaby/vbci, the fork work moved to on 2026-12-24, has no ruleset and had run no Quality Gate by then: there the gate's checks are run by hand before a commit, and nothing holds that. |

The tests that span crates live in `crates/repo`, a member of the workspace in `Cargo.toml`. The
records' schemas are in `crates/records`, and the warehouse is `crates/warehouse`, with its layers
in `crates/warehouse/schema.sql`. Its tests read USDA's zips and the pinned Wikidata revisions from
the cache: fill it once with `cargo run -p balaena-warehouse -- fetch`. The Quality Gate fetches
with the warehouse's binary from the build its tests use, before them. Readers share `crates/core`,
which reads `export/datapackage.json` and analyses a recipe against it; the command line,
`crates/vbci`, builds the export into its binary.

## Plan

### Decided with Jon, 2026-10-11

1. **The project's own data records are CC0** (ingredients, aliases, diet exceptions, recipes, and
   later farm reference data); the code stays MIT OR Apache-2.0. `DATA-LICENSE.md` lands in step 2.
   The cost: seed data under another license (open-tandoor-data's ODbL mappings, capycook's MIT
   ones) can come in only with its holder's permission.
2. **This plan,** reviewed on 2026-10-11 against USDA's downloads (SR Legacy 2018-04 and Foundation
   2025-04-24, 2025-12-18 and 2026-04-30), cooklang 0.19.0's source, and three prior-art searches.
   Facts below marked "scratch check" were seen then with throwaway scripts that are not in the
   repo, so they are `unknown` until a test holds them.
3. **Vegan and vegetarian, by the societies' standards.** Vegan is The Vegan Society's definition:
   "dispensing with all products derived wholly or partly from animals", a diet "avoiding all animal
   foods such as meat (including fish, shellfish and insects), dairy, eggs and honey"
   (https://www.vegansociety.com/go-vegan/definition-veganism). Vegetarian is the Vegetarian
   Society's criteria (https://vegsoc.org/trademarks/trademark-criteria), which exclude "Animal
   rennet or any other by-product of slaughter", gelatine and isinglass, and "Animal carcass fats
   (including suet, lard or dripping)", and accept "Vegetarian rennet used in cheese-making". Both
   read on 2026-10-11. So honey is vegetarian and not vegan, and a cheese whose rennet USDA's name
   does not give is vegetarian: unknown. The cost: fewer answers are yes than under "no meat or
   fish".

### Decided with Jon, 2026-10-12

1. **A recipe line the data gives more than one weight shows the range.** When a food's USDA
   portions in a line's unit disagree and its note does not choose among them (a cup of raw onion
   is 160 g chopped and 115 g sliced), or its amount is a range (2-3 cloves), the report gives the
   least and the greatest and carries both into the totals; it never picks one. The cost: totals
   can be ranges.

### Decided with Jon, 2026-10-16

1. **An ingredient's organism is read from USDA first, then Wikidata.** Its NCBI Taxonomy id comes
   from the "NCBI Taxon" USDA's data gives a Foundation food; where no Foundation food has the
   organism, from a Wikidata item pinned to one revision. Wikidata's structured data is CC0, as our
   records are (its licensing page, read 2026-10-16). The GBIF Backbone Taxonomy is not a source:
   it is CC BY 4.0, and whether its bare ids may sit in CC0 records is the question still open for
   FoodOn's. The cost: Wikidata is a second upstream, pinned item by item, and an ingredient whose
   organism neither has stays without one.
2. **A crop's lineage is read from Wikidata's parent taxon, not NCBI's dump** (Jon: "your call",
   after NCBI's dump had first been recommended and agreed). NCBI's own lineage would be the direct
   referent for NCBI's ids, but its terms are not CC0: NCBI "places no restrictions on the use or
   distribution of the data", and warns that submitters "may claim patent, copyright, or other
   intellectual property rights" (www.ncbi.nlm.nih.gov/home/about/policies, read 2026-10-16). The
   export is not written while a publisher licenses its data otherwise than CC0, so pinning the dump
   would have meant weakening that rule. The cost: Wikidata's classification stands in for NCBI's,
   and a crop below its ingredient's species pins its parent's item too.

### Decided 2026-10-17

1. **What an ingredient is made from is its record's to say, and a review's to decide** (Jon: "your
   call"). Wikidata's P186 (made from material) was read for the seven ingredients made from
   something on 2026-10-17: lemon juice's names lemon, a food VBCI has since this step, and tofu's
   soy bean, beside soy milk and the soybean plant; olive oil's names the olive plant, vegetable
   broth's classes (winter vegetable, condiment, bean, cereal), parmesan's cow's milk and calf
   rennet, and brown rice and red lentils have none, only P279 (subclass of) rice and lentil. Read
   from Wikidata, two of the seven would have their link and five would be typed anyway. EFSA's
   FoodEx2 draws the same line: raw commodities are "the parts physically separated from a living
   source after harvesting (plants)", and derivatives "food products obtained from raw commodities
   by applying a process that changes the nature of food" (Eftimov, Korošec and Koroušić Seljak,
   *Nutrients* 9(6):542, 2017, read 2026-10-17). VBCI takes the line, not FoodEx2's data, which is
   reused with EFSA acknowledged. The cost: nothing but review holds whether an ingredient is
   harvested; the load holds what follows from it.
2. **A bare count is whole items, weighed by the count units `units/count.toml` marks whole** (Jon:
   "your call"). A line such as `@onion{1}` had no grams. Of the 18 ingredients' 34 forms, raw
   carrot, onion, potato and tomato, cooked onion, potato and tomato, and canned tomato have USDA
   portions in small, medium or large, and the lemon in "fruit", which no count unit read until
   step 14 (scratch check, 2026-10-17). Grouping the export's portions in head, each, small, medium
   and large by the words outside parentheses beside the unit found 4 that name a part or a pack
   (a turkey's "medium slice", twice; raisins' "small box"; a graham cracker's "large rectangular
   piece") and 16 fast-food servings and drinks named by their size; and "fruit" reads three
   juices' "fruit yields", the juice of one fruit. None is a food of VBCI's ingredients. Passed
   over: each ingredient's record naming the units a bare count of it is weighed by. Naming the
   units its food has portions of one whole item in, it would give the 18 ingredients the same
   grams, at a field in each record. open-tandoor-data gives 27 of its foods one weight per piece
   (`docs/prior-art.md`, "Bare counts"), one number where the range rule (decided 2026-10-12)
   gives the range. The cost: a unit marked whole holds for every food, so a food whose portion in
   it names a part is weighed by that part as one whole item.
3. **A bare count by an alias ending in a count unit's name counts in that unit** (Jon: "your
   call"). Read from the alias's last word, not typed in its record: the warehouse derives it
   (`gold.ingredient_alias_unit`) and `docs/ingredients.md` shows it. In 1,461 public Cooklang
   recipes (`docs/prior-art.md`, "Bare counts"), 25 lines were bare counts of garlic written
   `@garlic cloves{2}` or `@garlic clove{1}`, which had no grams, as garlic has no portion of one
   whole item. Of the 174 lines whose name, read from the recipe's text, has two or more words and
   ends in a count unit's name, 12 have a name holding a comma, "with", "from" or a parenthesis,
   whose last word need not be what is counted ("celery rib with leaves", "potatoes, cut into 1-inch
   pieces"); none of VBCI's 49 aliases holds one, nor do the 35 step 16 adds. Whether each of the
   other 162, in 52 names, reads right is a reading of the name: "bay leaves" and "thyme sprigs" do;
   in "ground cloves" and "whole dried cloves" the word is the spice, and each of the 11 lines of
   "ground cloves" had a unit, while the one of "whole dried cloves" was a bare count. Passed over:
   each alias naming its unit in its ingredient's record, which would rule out a misreading at the
   cost of a field in the alias, a plain string in every record. ingredient-parser's tests hold that
   "2 garlic cloves" has "cloves" as its unit. The cost: an alias's unit holds without anyone typing
   it, so it is right only as far as a review of the alias sees it.
4. **Granulated sugar's vegan answer is unknown** (decided with Jon: "your recommendation"). USDA's
   "Sugars, granulated" does not say whether it is cane sugar or beet sugar, and cane sugar in the
   US and Canada may be filtered through bone char: a reply on The Vegan Society's blog, by a
   commenter the page does not identify, "it's in the US and Canada that cane sugar is filtered
   through bone char, but not all of it" (2015), and a post on its blog by Sarah Cook, whose views
   the blog says are not necessarily the Society's, "the vast majority of sugar in the UK is not
   bleached with bone char so most of the big brands are fine. However, you might want to use
   unbleached sugar to be on the safe side if you are not sure where the sugar comes from" (2016),
   both read 2026-10-17. An exception sets only what a food's name gives evidence for, so its
   category's unknown stands. Passed over: yes, on the post's "most of the big brands are fine",
   which is of UK sugar, while USDA's foods are American. Its vegetarian answer, unknown by its
   category, is unknown for the same reason, by my reading of the Vegetarian Society's criteria,
   read 2026-10-17: they exclude "Any food or ingredient made with processing aids created from"
   "Animal flesh or body parts", and bone char is made from animal bones. The cost: a recipe with
   sugar is vegan unknown unless another line makes it no.
5. **Baking powder's answers are unknown** (decided with Jon: "your recommendation"). USDA's
   "Leavening agents, baking powder, double-acting, sodium aluminum sulfate" gives its acid salt but
   not the filler that its 27.7 g of carbohydrate in 100 g shows, and an exception sets only what a
   food's name gives evidence for, so its category's unknown stands, as sugar's does. Passed over:
   yes, on what baking powders usually hold, a starch, which USDA's name does not say. The cost: a
   recipe with baking powder is unknown unless another line makes it no; the 1,461 recipes name it
   155 times, and the one that answered vegan yes, "Self-Rising Flour", is now unknown.

### Decided 2026-12-24

Work moved to a fork, YoungMoolahBaby/vbci (Jon: "let's just focus on our fork as i think our fork
will become the primary"), and a change can hold more than one step (Jon: "it also doesnt need to be
one small thing per pr"). The choices below were made in steps 17 to 19 and are Jon's to confirm.

1. **A pack that gives its weight is weighed by it.** `28-oz can` states a weight, so tomatoes
   packed in juice are 28 oz. USDA's own can of them is 190 g and gives no size, so it is used only
   for a can that gives none. Passed over: reading `28-oz can` as USDA's can, a quarter of the
   weight. The cost: a label's weight is taken as the food's exactly.
2. **For a food USDA weighs drained, the stated weight counts by the share USDA's cans give.** A
   15-oz can of chickpeas counts its liquid. USDA has the same can drained, 253 g, and with its
   liquid, 448 g, so 15 oz is 240 g of chickpeas. Which food is the other's undrained one is typed
   in the form's record and reviewed. Passed over: the whole 425 g, which counts the liquid as
   chickpeas; USDA's 253 g whatever the size; and matching the two foods by name. The cost: the
   share is taken to be the same in every size of can.
3. **A line in cans is of the canned form.** `@chickpeas{1%can}` was read as dry chickpeas, the
   default form, which have no can. A note naming a state still wins.
4. **Extra large and jumbo are whole items, as small, medium and large are.** So `@eggs{1}` is 38–63
   g, where it was 38–50 g: the range rule (decided 2026-10-12) gives all USDA's sizes. Passed over:
   taking a bare egg as large, which no data says. The cost: a wider range for the most common way
   recipes write eggs; `@large eggs{2}` is now 100 g exactly, where it was 76–100 g.
5. **A size before a unit chooses a portion that has it, and otherwise changes nothing.** `large
   slices` of onion are USDA's large slice; USDA's clove of garlic has no size, so `large cloves`
   are its cloves, and the line says the size chose nothing.
6. **A word before a name can give its state: fresh is raw, dried is dry, tinned is canned**, beside
   the records' own words. "dried oregano" is oregano, dry, where "oregano" is an alias and "dried
   oregano" is not; a note's "(dried)" reads so too. A name's state comes before its note's, as in
   `@fresh dill{1%Tbsp}(or 1 tsp dried)`. A state with no form finds no food: USDA has no fresh
   oregano, and it is not weighed as dried. Passed over: an alias for each pair, to type and review.
7. **A name that recipes use for two foods finds neither.** "ginger" is the ground spice in the
   gingerbread and the root in the noodles; "coriander" is a seed or a leaf, "cloves" are whole or
   ground, and "oil" is any. "fresh ginger" and "ground ginger" are read. Nor is a near food used
   for one USDA lacks: kosher and sea salt, instant yeast, nutritional yeast, smoked paprika, red
   pepper flakes, Dijon mustard. The cost: 43 lines of "ginger" and 43 of "oil" reach no ingredient.
   (Kosher and sea salt, instant yeast, smoked paprika and red pepper flakes are read since step 26:
   2026-12-25, 15 and 18, below. "Ginger", "coriander", "cloves" and "oil" are read as all they may
   mean since step 27: 2026-12-25, 19.)
8. **A herb's default form is a review's reading of how the recipes measure it.** Fresh for parsley,
   cilantro, basil, dill and rosemary, which they measure by the cup, tablespoon, sprig or bunch
   more than by the teaspoon; dried for thyme, half of whose lines are in teaspoons; oregano has
   only a dried food. The cost: a teaspoon of plain "basil" is weighed fresh.
9. **Cocoa powder and oats are vegan and vegetarian by exceptions, and honey is vegetarian and not
   vegan** (honey: decided with Jon, 2026-10-11). USDA's names give cocoa alone, unsweetened, and
   oats alone, not fortified. Powdered and brown sugar stay unknown, as granulated sugar is. So do
   maple syrup, cream of tartar, mayonnaise and shortening, whose names do not say what they are
   made with or clarified by.
10. **A cup of heavy cream is a cup of it as poured, 238 g.** USDA gives a cup whipped too, 120 g,
    and the range of the two, 120–238 g, was one no recipe means. A form now lists the portions that
    count only where a line names them; heavy cream, cream cheese (a whipped tablespoon) and walnuts
    (a cup in the shell) do. "1 cup, whipped" keeps the range, as it can be measured before whipping
    or after. Passed over: picking by the words of USDA's name for the food, which gives cream's cup
    but also a cup of cherry tomatoes for a cup of tomatoes. An avocado's cup, cubed, sliced or
    pureed, keeps its range, as recipes mean each.
11. **USDA's lime is read as the Persian lime.** Its name gives no species, but its size does: 2
    inches across, 67 g, with 44 g of juice, where Key limes are smaller. Lime juice, with no
    organism in step 18, is now made from it.

### Decided 2026-12-25

Made in step 20, and Jon's to confirm.

1. **A whole red onion is 197 g and a yellow one 143 g.** USDA's Foundation foods weigh both, 30 red
   and 44 yellow, in a unit named "Onion", which no count unit read: step 18 took them to have no
   portion. A small, medium or large one still has no grams. Passed over: the sizes of USDA's
   "Onions, raw", whose large onion, 150 g, is lighter than its red one.
2. **In "green onion" the last word is the food, not a unit.** With onion a count unit, the rule of
   2026-10-17 would have counted green onions in it, and they have no portion in it. An alias's last
   word is not read as a unit of whole items where it is itself an ingredient's alias. The cost:
   none found; such an alias's bare count is of whole items either way.
3. **A box of raisins and a cup of pureed strawberries count only where a line names them**
   (`if_named`, decided 2026-12-24). USDA's "small box (1.5 oz)" reads as a small raisin, 43 g. A
   cup of almonds keeps the range of whole, sliced, slivered and ground, as a cup of walnuts does.
4. **Extra virgin olive oil is read as USDA's olive oil of any grade** (step 21). Foundation's own
   food for it gives its fats alone: no energy, no vitamins, one portion. The oil stays an
   ingredient of its own, and its organism is still read from that food. The cost: its fats are
   those of olive oil in general.
5. **A name is read past words for how its food is prepared** (step 22): ten for a cut, such as
   chopped, and eleven others, such as melted, cold and packed. "garlic, minced" is garlic, and
   "sliced almonds" are weighed by USDA's sliced cup. Only words that make no other food are read:
   not "soft" ("soft tofu") or "hot" ("hot pepper"), nor "crushed", "ground", "toasted", "peeled" or
   "rinsed". Passed over: an alias for each pair, to type and review. The cost: a name with any
   other word still finds nothing.
6. **Where such a word leaves the food unclear, the line finds none.** "Chopped" or "diced" tomatoes
   are of the canned form in cans, and otherwise not read; nor are shredded parmesan, a food of its
   own to USDA, chopped spinach, sold so frozen, or grated lemon and lime, which mean the zest. A
   cut herb is a fresh one, so "chopped oregano" is not weighed as dried. The cost: 13 lines of the
   public recipes.
7. **An ingredient marked "(optional)" counts as any other**, as cooklang's own mark for one, `@?`,
   does already. Whether it should count in what a recipe is told is the fourth layer's to ask.
8. **A can of tomatoes that gives no weight has no grams** (step 23). USDA's can of them is 190 g;
   in the public recipes each can of tomatoes that gives its weight is of 14 to 28 oz, 397 to 794 g.
   USDA's can counts only where a line names it (`if_named`). The cost: four lines lost their grams,
   which were less than half of what such a can holds.
9. **A size in a name or a note is the item's size.** "2 small onions" are two of USDA's small ones,
   and a "small red onion" has no grams, as `@red onion{1%small}` has none: USDA weighs a red onion
   of no size. Until now a note's "small" that no portion had was passed over, and the line weighed
   as if it had none. A size beside a clove, a stalk or a head still changes nothing where no
   portion has it, and the line says so (decided 2026-12-24).
10. **"tin" is a can, "item" is `each`, and "glove" is a clove**, a common slip in the recipes.
    `each` counts whole items where the food has no portion in it, as no unit does: "2 each" lemons
    are two lemons.
11. **A name of meat, fish, milk, egg or honey says no where VBCI has no such ingredient** (step
    24). Chicken thighs were "no food", so a recipe of them was vegetarian unknown. A name is read
    only where each word in it is known: "chicken of the woods", "soy chorizo" and "butter beans"
    say nothing. It never says yes, so a wrong word here can make an answer too strict and not too
    loose. A cheese is not vegan, and stays vegetarian unknown for its rennet. "bacon bits",
    bouillon and stock cubes stay unknown: some are of no animal.
12. **An optional ingredient decides no answer, and the answer says to leave it out** (step 25; Jon
    was told of it before it was built, with "Parmesan (optional)" in a recipe named vegan, and said
    to push when all is finished). "yes, leaving out Parmesan (optional)" says both what the recipe
    is and what would change it. The cost: who adds the Parmesan must read the whole answer, so it
    stands in the answer and not in a note below. "For garnish" is not optional.
13. **A recipe is not refused for its timers.** Weeks and months are no unit of time to cooklang, so
    a recipe for vanilla extract had no answer at all. A timer in cups or grams still refuses it: in
    the public recipes "~" there means "about", and the amount is a food's ("~{0.25%cup} more
    honey"). To pass over it could hide a food from the answer.
14. **A pinch has no grams.** USDA weighs a dash of salt, 0.4 g, and of black pepper, 0.1 g, and no
    pinch of any food; no source read says a pinch is a dash. The line says it has no grams, and the
    sodium total says how many lines it covers. Passed over: a pinch as a dash, or as a sixteenth of
    a teaspoon, a kitchen custom with no source here.
15. **A food USDA has in another grain gives the diet answer, and no spoon of it is weighed** (step
    26). Kosher and sea salt are salt, and a teaspoon of either holds less than table salt's 6 g by
    an amount no source here gives. So "10 g kosher salt" is 10 g, "1 tsp kosher salt" has no grams
    and says why, and both are vegan. Red pepper flakes, instant yeast, caster sugar and granulated
    garlic are read so too. This changes choice 7 of 2026-12-24, which left them no food at all.
    Passed over: table salt's spoon, too heavy. The cost: 172 lines have no grams, and a sodium
    total that covers few lines says so.
16. **Cherry and plum tomatoes are ingredients of their own, weighed by the portions USDA names for
    them** among its tomatoes: 17 g for a cherry tomato, 62 g for a plum one. The tomato's own cup
    is then its cup chopped, 180 g, where it was 149 to 180 g with the cup of cherry tomatoes in it.
17. **Baker's yeast is vegan and vegetarian, by an exception.** USDA files it under baked products,
    whose foods stay unknown. Its name gives yeast alone, a fungus.
18. **Smoked paprika is read as USDA's paprika**, as sweet paprika is: USDA has one food for every
    kind. The cost: what smoking changes in it is not counted.
19. **A name that recipes use for several foods is read as every one of them** (step 27), where
    choice 7 of 2026-12-24 read it as none. Whichever plain oil "oil" is, it is vegan, and two
    tablespoons of it are 27 to 28 g; "coriander" is the leaf or the seed, and both are vegan. No food
    is picked. A name stays unread while USDA lacks a food commonly meant by it: "mustard" may be
    Dijon mustard, and "sage" the fresh leaf. (Both have an answer since step 32, and no numbers:
    26, below.) Passed over: the food most recipes mean, which would be a guess for the rest. The
    costs: some ranges are wide, half a head of lettuce being 82 to 378 g;
    and "1/4 tsp cloves" has no grams, as USDA weighs no spoon of whole ones.
20. **Meats, broths and sauces are ingredients too** (step 28). Their names said no for a diet
    already; as ingredients they give grams and nutrients as well. Nine foods get their answer by an
    exception, as USDA's name gives what is in them: fish and oyster sauce, chicken and beef broth
    and stock, milk chocolate, and coffee brewed and instant, which is a plant's. A line's weight is
    taken as USDA's food, which for a wing or a drumstick is without its bone, so "750 g chicken
    wings" counts the bones as meat. Passed over: leaving meats out until a bone's share is known.
21. **"Chocolate chips" is read though its foods do not share a diet**: milk chocolate holds milk,
    and USDA's dark kinds do not say. The answer stays unknown, and the line has its grams.
22. **USDA's food for a near kind is linked only where a review can say what differs.** Whole
    mustard seeds, cinnamon sticks, cardamom pods, orzo and espresso powder take their nutrients from
    USDA's ground, plain or common kind and none of its spoons or cups. Low-sodium broth is
    not read as USDA's plain broth, which is saltier; the vegetable one has an answer and no numbers
    since step 35.
23. **A line that gives a choice is every food it names** (step 29): "tamari or soy sauce" is vegan as
    both are, "butter or vegetable oil" is unknown as only one is, and neither is picked. Where one
    side has no weight the line has none, as a cook may use that one; a shared name is looser
    (choice 19), as there the other reading is likely the wrong one. Passed over: the first side
    alone, which would call "butter or vegetable oil" not vegan; and reading each side as it stands,
    which would make walnuts of "walnut or almond butter". The cost: that line stays unread, as
    VBCI has no walnut butter. ("Rice or white vinegar" was unread too, and is two vinegars since
    step 30 gave VBCI the name of the first.)
24. **A food USDA lacks has an answer, and no numbers** (step 30). Nutritional yeast is vegan whether
    or not USDA weighs it, so a review says so in `without_usda.toml`, with why, and the report says
    that nothing of it is in the totals. An answer is yes only where every make of the food is of
    plants, fungi, minerals or water. So Dijon and whole grain mustard are unknown, as some makes
    hold white wine (Grey Poupon's label does, Maille's does not, read 2026-12-25), and wine may be
    cleared with isinglass; and vanilla paste and chipotles in adobo are unknown for their sugar.
    White wine, champagne and sherry vinegar are unknown for the wine, and red wine vinegar with them
    since step 31 (Jon: "yes please", 2026-12-25), where its USDA category had made it yes. Plain
    "vinegar", which may be it, is unknown too. Passed over: a
    near USDA food's numbers, which would be a guess. Left out for now: liquid smoke, as what its
    makes hold was not confirmed.
25. **"Vegan" in a food's name is taken at its word** (step 30). A recipe that asks for vegan butter
    asks for one that is vegan. "Vegetarian" gives a vegetarian yes and leaves vegan unknown. Only a
    name that starts with the word is read so, and only of one food.
26. **A name for any of a kind of food has an answer, and no numbers** (step 32). "Nuts", "berries"
    and "salad leaves" are plants whichever a cook takes, and "sage" is a leaf, fresh or dried, so
    each is vegan; "mustard" may be a Dijon with wine in it, so it is unknown, and so is "plant milk",
    which some makes sweeten. The report says that no one USDA food is it. Passed over: a shared name
    (19), which needs every food meant to be an ingredient, and USDA has no fresh sage.
27. **A bought mix some makes of which hold more than plants is unknown** (step 32). As shops and
    makers list them, read 2026-12-25, Divina's kalamata olives hold red wine vinegar and Kikkoman's
    panko sugar, each unknown already, McCormick's taco seasoning whey, and Mae Ploy's red curry
    paste shrimp. The taco seasoning needs an exception, as USDA files it with spices. Dutch-process
    cocoa is yes by an exception, as plain cocoa is.
28. **USDA's food is linked without its spoons and cups where the shape differs** (step 32), as
    choice 22 has it: pearl onions, dried minced and granulated onion, tapioca starch, ice, large
    marshmallows and Himalayan salt are weighed by a line's own weight alone, and French bread too, as
    USDA's slice of it is 139 g. The cost: "1 cup pearl onions" has no grams. Canned pineapple is
    USDA's drained, as canned beans are, and crushed pineapple is with its juice.
29. **An unknown answer says what to check** (Jon: "yes please", 2026-12-25; step 33). "Unknown" for
    sugar is right and of little use to a cook; "vegetarian if the sugar is not filtered through bone
    char" is as right, and can be settled at the shelf. So each food left unknown has a condition a
    review wrote, enough by itself to make it yes, and a report lists those of the lines that leave a
    recipe unknown. The answer stays "unknown": VBCI has not seen the packet. Where VBCI does not know
    all a food may hold, the condition is that its label or maker says so, with what it most often
    turns on. Passed over: a fourth answer, "maybe", which would sort recipes by VBCI's own doubt; and
    calling sugar yes. The cost: a condition is only as good as its review. Sources, read 2026-12-25:
    the Vegetarian Resource Group, "Is Organic Sugar in England and Throughout Europe Always Vegan?"
    (2023-06-06), where the Vegetarian Society writes "We don't accredit any sugar products that are
    processed with bone char", which bears out choice 4 of 2026-10-17, and which finds that beet sugar
    and USDA organic cane sugar are not; its posts on maple syrup, where a few producers may still use
    lard, butter, milk or cream against foam; and shops' and makers' lists of what a product holds,
    for lard in a pie crust, anchovies in Worcestershire sauce and cane sugar in vegetable broth.
30. **A word that adds nothing to a food leaves its diet answer** (step 34; begun from the 158
    recipes one unread line kept from a vegan answer). Crushed, peeled or toasted almonds are almonds,
    so they are vegan, and are not the almonds USDA weighed, so they have no numbers. "Diced
    tomatoes" may be fresh or canned, and either is vegan. Passed over: USDA's plain almond for the
    toasted one, which would be near and not it (5, above); "roasted", "salted", "pickled" and
    "mashed", as nuts sold so may hold gelatine, pickles sugar and mashed potatoes milk; and "fresh"
    for what is made, as fresh pasta is often of egg.
31. **What follows a comma or stands in parentheses is read as a note is** (step 34), where each word
    is one of a list a review can read, or an amount: "for garnish", "cut into 1-inch pieces",
    "(alternative)". A word not listed still stops the line, as it may name another food ("figs,
    candied citron"), and so do a percentage and an "or" between two cuts.
32. **What is drained is not dry** (step 34). "1 1/2 cups chickpeas (drained)" was weighed as dry
    ones, 300 g, over twice the food. It has the diet answer and no grams now, unless the line is in
    cans or says the beans were soaked. The cost: two lines of the public recipes lost their grams.
33. **A food USDA calls sweetened is unknown, as its sugar is** (step 34). Dried cranberries, sweetened
    coconut, applesauce and soy milk, and sweet pickles were yes by their category, and condensed milk
    was vegetarian, against choice 4 of 2026-10-17. Five recipes lost a yes by it. A name that does not
    say so is still answered by its category, but where a review knows better (36, below).
34. **A made food is unknown where one make of it holds what VBCI has no yes for** (step 35), as 24
    says, and the check names it. Garlic paste: one maker's tube lists whey. Xanthan gum: the
    Vegetarian Resource Group found some made with an enzyme from egg white, so it is unknown for
    vegan and yes for vegetarian. Sprinkles: many are glazed with shellac. Roasted red peppers: some
    jars hold wine vinegar. Of the foods linked in this step, creamed corn, cranberry sauce, sweet
    relish and almond paste are unknown for their sugar, against their category's yes.
35. **A food sold in several forms, with nothing to say which, has an answer and no numbers** (step
    35): jackfruit, ripe or young in a can; fava and butter beans, fresh, dried or canned; artichoke
    hearts; pectin, liquid or dry; "tin tomatoes", whole or cut. Passed over: USDA's ripe jackfruit
    for all of it, and one tomato's weight for "1 tin tomatoes", which was tried and taken back.
36. **Ketchup and balsamic vinegar are unknown** (Jon: "yes please", 2026-12-25; step 36). Some
    ketchup holds sugar, and the balsamic vinegar most often sold blends grape must with wine
    vinegar, so 34 holds of both, against their category's yes. Traditional balsamic is of grape must
    alone, and its check says so.
37. **Peanut butter, hummus and canned kidney beans are unknown** (Jon: "yes please, check those
    three", 2026-12-25; step 37), by the labels USDA publishes (FoodData Central's Branded foods,
    searched that day). Sugar is in 93 of 126 labels of peanut butter and 35 of 144 of kidney beans;
    of about 130 of hummus it is in a few plain ones, and dried milk or yogurt in two (2434731,
    1899572). Dry kidney beans stay yes. Of the other canned beans, sugar is in 4 of 128 labels of
    great northern, 3 of 129 of pinto, 2 of 252 of chickpeas, 1 of 137 of black and none of 106 of
    cannellini. They stay yes, the four with a note (38).
38. **Canned beans a few makes of which hold sugar stay yes, and a report says to check the label**
    (Jon: "yes please, add that note", 2026-12-25; step 38): great northern, pinto, chickpeas and
    black, by the counts in 37. Passed over: unknown, as 34 read strictly has it, which takes a yes
    from every recipe with a can of them for at most 4 labels in 128; and yes with nothing said. The
    cost: a cook who passes over the note may buy such a make. It is decided of these four, and sets
    no share of makes below which a food stays yes. Navy beans have it too (40).
39. **The command is `vbci`** (Jon: "can we update the cli so its vbci {} instead of balaena {}",
    2026-12-25; step 39), as are its package and folder, so `cargo run -p vbci` runs it. The old name
    is not kept beside it. The crates it is built from keep `balaena-`, which only who builds them
    types.
40. **Canned navy beans have the note of 38, and white beans none** (Jon: "yes please, check navy and
    white beans", 2026-12-25; step 40), by every label in USDA's Branded foods of 2026-10-29, where 37
    counted the first 200 a search gave. Of plain cans, those with no onion, garlic, spice, oil or the
    like, sugar is in 1 of 31 of navy beans and none of 16 sold as white beans. The same count bears
    out 37 and 38: 98 of 267 of kidney beans, 5 of 95 of great northern, 1 of 195 of black, 2 of 202 of
    chickpeas, 1 of 175 of pinto and none of 67 of cannellini. Passed over: a note on white beans
    because great northern and navy are kinds of them; a line that names no kind is taken as a can so
    labelled.

### Layers

| layer | where | what it is |
|---|---|---|
| records | `sources.toml`, `nutrients.toml`, `names.toml`, `without_usda.toml`, `ingredients/`, `crops/`, `diet/`, `units/`, `recipes/<name>.cook` | The system of record, reviewed by pull request. |
| upstream | USDA's zips and Wikidata's revisions, fetched by `cargo run -p balaena-warehouse -- fetch` into the user's cache, never committed | Pinned in `sources.toml` by sha256 and length, a zip with its URL and release and a revision with its id, and each publisher's license, quoted terms, and the citation it asks for. |
| schemas and loaders | `crates/records` | Typed schemas that refuse a key they don't know. |
| warehouse | `crates/warehouse`, DuckDB, described in a generated `docs/data-catalogue.md` | Bronze holds every file as read, with its sha256; silver holds typed rows with keys; gold holds views that answer questions. It can be deleted at any time. |
| export | `export/datapackage.json`, generated from gold by `cargo run -p balaena-warehouse -- export` | What runtime readers load, stamped with the sha256s it came from. |
| readers | `crates/core` (analysis), `crates/vbci` (the CLI), later the app | They read the export, and `crates/core` parses a recipe with cooklang: a recipe a user writes is not a record, so it does not pass through the warehouse, and VBCI's own recipes are analysed as a user's is. DuckDB never ships in the CLI. |

### Steps

Each step is done when its check passes. Steps 1 to 16 were one pull request each; from step 17 a
change can hold more than one (decided 2026-12-24).

1. **Skeleton.** The workspace, `rust-toolchain.toml`, `crates/repo` with the pinning tests, the
   Quality Gate's fmt, clippy and test steps, and this doc held to the code. Done:
   `every_dependency_is_pinned`, `the_gate_builds_with_the_lockfile`,
   `what_counts_as_a_cargo_command`, `the_toolchain_is_one_release`,
   `every_action_is_pinned_by_commit`, `the_architecture_doc_names_real_tests_and_files`.
2. **Prior art and the data license.** `docs/prior-art.md`, dated, from the 2026-10-11 searches
   (identifiers for foods and nutrients; tools that already link recipes to USDA data; farm
   software), and `DATA-LICENSE.md` with CC0's legal code in `LICENSE-CC0`. Done: each step below
   names what it reuses, `the_data_license_covers_every_records_path` and
   `license_cc0_is_the_cc0_legal_code`.
3. **USDA data, pinned.** `sources.toml` names SR Legacy (2018-04) and Foundation (2026-04-30, the
   newest release USDA lists) by sha256 and length, with USDA's terms quoted from its API guide:
   CC0. `cargo run -p balaena-warehouse -- fetch` refuses bytes whose sha256 differs: a URL is not
   an identity (scratch check: the "2018-04" SR Legacy zip is served with a Last-Modified of
   2023-10-25). Bronze holds each CSV as read, all text, with its file's sha256; CI fetches through
   a cache. Reuses DuckDB's `read_csv`, ureq for https, the zip crate, and sha2. Done:
   `bytes_that_differ_from_the_pin_are_refused`, `the_sr_legacy_row_counts_equal_usda_s_own`, and
   the rules above. GitHub's runners reach fdc.nal.usda.gov: this step's first run on GitHub (run
   38190614286) downloaded both zips, as pinned, before its tests.
4. **USDA's tables in silver, and our nutrients.** Silver types every SR Legacy and Foundation food
   (data types `sr_legacy_food` and `foundation_food`; the Foundation zip's sample and acquisition
   rows stay in bronze), meat included, with its category, and every nutrient row of those foods, or
   rejects a row with its reason. Foods are keyed by fdc_id (scratch check: the two datasets share
   none, and across three Foundation releases no fdc_id was dropped and none changed its
   description). Categories and nutrients are keyed by dataset (scratch check: 10 nutrient rows with
   the same id differ between SR Legacy and Foundation). `nutrients.toml` gives each of 16 nutrients
   its USDA codes, exactly and in priority order (sugars: 269, then 269.3), and the unit each must
   have; `gold.food_nutrient` gives each food's value per 100 g, and `docs/coverage.md` and
   `docs/data-catalogue.md` are generated. Found on loading: Foundation 2026-04-30 has 33 nutrient
   rows with no amount, for a nutrient its `nutrient.csv` lacks, and one row repeated; both are in
   `docs/coverage.md`'s rejected rows. Reuses no FDC reader, as the search found none;
   usda_fooddata's `schema.sql` (Apache-2.0, FDC's 2020-10 release) types these columns as silver
   does, as integers and text with a floating-point amount (REAL there, DOUBLE here), except
   `nutrient_nbr`, which it reads as REAL and silver keeps as text. Done:
   `codes_are_matched_exactly_not_rounded`, `a_nutrient_whose_unit_differs_is_refused`,
   `the_database_refuses_what_silver_s_keys_refuse`, `the_coverage_report_is_current`, and the rules
   above. USDA's portions and measure units come with step 7.
5. **Diet status per food,** vegan and vegetarian, by the definitions decided above, each answer
   yes, no or unknown, from records reviewed by pull request: the first that applies of an exception
   for it (`diet/exceptions.toml`, 71 foods, each with its reason; 73 from step 16), a naming rule
   within its
   category (`diet/rules.toml`, 14 rules, such as names starting "Cheese" in Dairy and Egg Products:
   vegetarian unknown), the animal organism a Foundation food records (`diet/taxa.toml`, from USDA's
   NCBI taxon attribute), and its category's class (`diet/categories.toml`, all 28 categories). An
   exception sets only the diet its food's name gives evidence for: a name that names an animal
   ingredient gives "no", and a dish usually made with one, whose name does not say, gives
   "unknown". `docs/diet.md` counts the answers and what decided them. Reuses USDA's organism
   attributes; cook.md's diet-badges (MIT) and Open Food Facts' flags are references only. Done: the
   fixtures hold (oyster mushrooms, salsify and scallop squash vegan; duck and turkey eggs
   vegetarian, not vegan; fish oils not vegetarian; Parmesan vegetarian unknown),
   `the_diet_fixtures_hold`, `each_food_s_answers_come_from_the_first_layer_that_applies`,
   `the_load_refuses_what_the_diet_records_rule_out`, `the_diet_report_is_current`.
6. **Ingredient identity and aliases.** One file per ingredient, `ingredients/<id>.toml`: a name,
   the aliases a recipe may call it by, and forms, each a state (raw, dry, cooked, canned, frozen,
   or as sold) linked to one USDA food by fdc_id and USDA's name; the first form is the default. 16
   ingredients with 31 forms so far: the red lentil soup's eight and eight staples, all linked to SR
   Legacy foods; in the nine ingredients where a Foundation food was compared too, the SR Legacy one
   had values for more of our 16 nutrients, and `docs/ingredients.md` gives each form's count.
   FoodOn ids are derived from USDA's data, which gives them for Foundation foods only, so none of
   these SR Legacy forms has one yet. Alias candidates, unknown until reviewed, come from SR
   Legacy's common names (none of the 31 linked foods has one, measured) and from the parentheses in
   USDA's names ("bengal gram", for chickpeas); OpenCookbook's and Wikidata's need their sources
   pinned first, a later step. capycook's and open-tandoor-data's mappings come in only with their
   holders' permission. Done, with the Done approved on 2026-10-11 ("an alias two ingredients claim"
   in place of "an alias naming no ingredient", as aliases live in their ingredient's file): an
   alias two ingredients claim, a form linked to a food outside the pinned release, and a form whose
   name is not USDA's are refused (`an_alias_is_plain_and_names_one_ingredient`,
   `the_load_refuses_a_form_that_is_not_usda_s`), and `docs/ingredients.md` is current.
7. **Units and portions.** cooklang's bundled units for mass and volume, their spellings and
   `fl oz`, and count units as a record, `units/count.toml`, clove, bunch and head among them, none
   a name cooklang knows. cooklang 0.19.0 builds only with its `aisle` feature on (its
   `ingredient_list.rs` imports `aisle` whatever the features), so that is on too. USDA's portion
   text is read by cooklang's bundled converter, the one step 9 reads recipes with: SR Legacy writes
   every portion's unit in its modifier (its measure unit is "undetermined" throughout), Foundation
   in its measure unit. `gold.portion` gives grams per unit, and for a volume unit grams per
   millilitre; a food may have several portions in one unit (raw onion: "cup, chopped" 160 g, "cup,
   sliced" 115 g), and which one a recipe's line uses is step 9's to settle. Found on loading: 18 SR
   Legacy portions have amount 0, and are rejected; 25 portions in ounces or pounds differ from the
   unit's grams by more than 2% (USDA lists one ounce of instant oatmeal prepared with water at
   177 g), and are kept and listed. Done, with the tests in the rules above: every portion of a
   silver food is kept or rejected, every kept portion's unit is read or listed in
   `docs/portions.md`, which counts them, and the report is current.
8. **The export.** Gold written to one file that `crates/core` reads, with the sha256s it came from.
   The format reused is a Frictionless Data Package, version 2 (https://datapackage.org, read
   2026-10-12): `export/datapackage.json` holds eight gold views, foods with their diet answers,
   nutrients, amounts per 100 g, portions, count-unit names, ingredients, aliases and forms, each a
   table resource with its rows inline, one per line, so a diff of the file reads row by row. The
   sha256s are in `_lineage`, as the spec marks a property software writes with `_`; its own `hash`
   is a resource's hash of its own data, and these are hashes of the files the rows came from.
   Passed over: SQLite (binary diffs, and a C library in every reader), Parquet (binary, and the
   parquet crate in every reader), and CSV files with a descriptor (several files where this step
   says one). `crates/core` reads it with serde_json, which `Cargo.lock` already held. On 2026-10-12
   the file was about 9.0 MB, and 0.87 MB under gzip -9. Done, with the tests in the rules above: a
   test holds it to what the warehouse writes, and `crates/core` reads every value back equal to
   gold's.
9. **Analysis and recipe reports.** `crates/core` analyses a recipe, a record's or a user's,
   against the export (`src/recipe.rs`), with cooklang 0.19.0's parser and bundled units: each
   ingredient line finds its ingredient by alias and its form by the state its note names; its
   grams come from its unit's definition, from the food's USDA portions in its unit, or from grams
   per millilitre in the food's other volume portions; and its nutrients and diet answers come
   from the food. How sure each number is comes from how it was reached, never typed: each line
   says how, or why it has no grams; an amount the data does not pin to one number is a range
   (decided above); and each total says how many lines it covers. A line with no unit
   (`@onion{1}`) has no grams (steps 14 and 15 weigh it).
   `cargo run -p balaena-warehouse -- recipes` writes `docs/recipes/<name>.md` for each
   `recipes/<name>.cook`; the first is the red lentil soup of the 2026-10-11 draft, with its onion
   as `{1%medium}`. Done, with the tests in the rules above:
   the soup's report is current. On 2026-10-12 it answered vegan no (parmesan) and vegetarian
   unknown (parmesan, by its naming rule; vegetable broth, by its category), found the lentils dry
   and weighed the garlic by its clove portions.
10. **The CLI.** `crates/vbci`, the binary `vbci` (`balaena` until step 39): `vbci analyze
    <recipe.cook>`, `vbci search <words>... [-n N]` and `vbci info`, taking its data only from the export,
    which `include_str!` builds into the binary, so it carries the data it was built with and runs
    outside the repo. Its arguments are parsed by clap 4.6.7's builder with its default features
    off, which adds anstyle, clap, clap_builder and clap_lex to `Cargo.lock`. Searched on 2026-10-12
    and passed over: lexopt 0.3.2 (one crate, but help and errors by hand, and MIT alone), bpaf
    0.9.28 (one crate, with 8.5 million downloads to clap's 1.2 billion), pico-args 0.5.0 and
    gumdrop 0.8.1 (no release since 2022), argh 0.1.19 (BSD-3-Clause, and 11 crates), and clap with
    its derive (about 20 crates). On 2026-10-12, a macOS arm64 release build was 11.2 MB; each
    command took 0.11 to 0.12 s, but the first run after the build 0.46 s. `search` is for writing
    aliases and forms: no number is derived from what it finds. There is no `--json` or `--servings`
    yet: JSON output would be a format to hold, added when the app needs one. Done, with the tests
    in the rules above.

The second arc, farm reference data, began on 2026-10-16.

11. **Each ingredient's organism.** Each ingredient names its organism by NCBI Taxonomy id, read
    from a Foundation food or a pinned Wikidata item, or says why it has none (decided above). Every
    form of the 16 ingredients links an SR Legacy food, and SR Legacy records no taxon; of the 469
    Foundation foods, 359 record an "NCBI Taxon", 142 taxa in all, none for one food twice (scratch
    check, 2026-10-16; `silver.usda_food_organism` holds the 359, and its key the last). 13
    ingredients read a Foundation food, red lentils "Lentils, dry" and tofu a soy milk among them;
    lemon juice and cumin read Wikidata's lemon juice and cumin seed items, each through its natural
    product of taxon; vegetable broth has none. Wikidata's pages give no plain content for an item,
    so a revision's content comes from its revisions API, and its sha256 is pinned. Reuses
    serde_json and ureq. Done, with the tests in the rules above.
12. **Crops.** Each crop names the ingredient it yields and the state it is harvested in, and its
    organism through a pinned Wikidata item, which must be its ingredient's organism or one step
    below it by the item's parent taxon (decided above). Ten crops yield nine ingredients; carrot,
    as the cultivated subspecies, and cherry tomato are one step below their ingredient's species.
    Lemon, olive, soybean and rice waited for ingredients they yield as harvested; lemon juice,
    olive oil, tofu and brown rice are made from them (step 13 adds lemon and soybeans). Measured on
    2026-10-16: NCBI's lineage puts cultivated carrot, cherry tomato, cauliflower and Brussels
    sprouts one step below their species, and Wikidata's parent taxon agreed for all four (scratch
    check). The OpenFarm rescue's 340 CC0 records (`docs/prior-art.md`) are not loaded: their
    growing fields have no reader yet. Done, with the tests in the rules above.
13. **What each ingredient is made from.** Each ingredient says it is harvested, made from other
    ingredients, or made from what is no ingredient and why (decided above), and a crop yields only
    a harvested ingredient, raw or dry: until this step, nothing but review held that a crop yields
    its ingredient as harvested. Of the 18 ingredients, 11 are harvested; lemon juice, tofu and red
    lentils are made from lemon, soybeans and lentils; olive oil, brown rice, parmesan and vegetable
    broth name none. Lemon ("Lemons, raw, without peel") and soybeans ("Soybeans, mature seeds,
    raw") are new, so the lemon and soybean crops load. Olive and rice still wait: USDA's two pinned
    releases have no food for olives as picked, their olives being canned, pickled or stuffed, or
    for paddy rice (searched by description, 2026-10-17). The lemon's organism is read from
    Wikidata's lemon fruit item, as Foundation foods have no lemon, and soybeans' from the soy milk
    tofu's is. Done, with the tests in the rules above.
14. **Bare counts.** A recipe line with no unit, such as `@onion{1}`, counts whole items (from
    step 15, unless `gold.ingredient_alias_unit` gives its name a unit), weighed by the food's
    USDA portions in the count units `units/count.toml` marks whole (decided above): head, each,
    small, medium, large and fruit. "fruit" is new, and reads 70 of USDA's portions that no unit
    read, the lemon's two among them. One raw onion is then 70–150 g, a raw carrot
    50–72 g, a raw potato 92–369 g, a raw tomato 91–182 g and a lemon 58–84 g. Garlic, whose count
    portions are cloves, and spinach, a bunch, a leaf or a package, have none, nor has cooked
    carrot, whose one portion of a whole carrot reads "carrot", a phrase no unit reads. The export
    carries `gold.count_unit`, each count unit and whether it is whole. Done, with the tests in the
    rules above.
15. **A bare count in its name's unit.** A recipe line with no unit whose name is an alias ending
    in a count unit's name, such as `@garlic cloves{2}`, counts in that unit (decided above): 2
    cloves, 6 g. Of the 49 aliases, "garlic clove" and "garlic cloves" end so. The export carries
    `gold.ingredient_alias_unit`, its own view because `crates/core` refuses a foreign key that can
    be null (`Export::load`). Where the food has no portion in the unit, the line has no grams and
    says so, and does not count whole items instead. Measured first, on 2026-10-17: step 15 was to
    let a note narrow word by word, but in the 1,461 recipes a note met portions that disagree 9
    times, and neither today's matching nor two by words narrowed any. Done, with the tests in
    the rules above.

16. **Staples.** Eleven ingredients that recipes name most and VBCI lacked, chosen by how often the
    1,461 public Cooklang recipes name them: salt, sugar, butter, black pepper, flour, eggs, water,
    vanilla extract, milk, baking powder and baking soda. Each is linked to an SR Legacy food. Their
    organisms follow step 11's order: butter and milk the cow, eggs the chicken and flour wheat,
    from Foundation foods; black pepper and vanilla from Wikidata, vanilla through the vanilla
    bean's item, as no item for vanilla extract names a taxon (four more pins, 20 in all); salt,
    sugar, water, baking powder and baking soda none. Their origins follow step 13's line: eggs,
    milk and black pepper harvested, black pepper dry, as cumin is; butter made from milk; the rest
    made from what no ingredient is; and parmesan, made from cow's milk, is now made from milk.
    Aliases are the recipes' own spellings, less "kosher salt" and "sea salt", lighter per teaspoon
    than table salt, and "salted butter", saltier. Water and baking soda are vegan and vegetarian by
    exceptions, the first that raise a vegan answer to yes (the exceptions of two light butters
    already raise a vegetarian one); granulated sugar stays vegan unknown and baking powder unknown
    (decided above). Measured on 2026-10-17 with the CLI built from this step, on the recipes: of
    13,858 lines, those that reach an ingredient went from 1,437 to 5,635, and those with grams from
    1,253 (1,228 before step 15, and the 25 it weighs) to 4,789; the recipes answering vegan no went
    from 58 to 611. Done, with the tests in the rules above.
17. **Lines without grams, and Windows.** The groups of lines step 16 left without grams, where the
    data has an answer: sticks of butter (USDA's 113 g), extra large and jumbo eggs, lemon juice by
    the lemon (USDA's "lemon yields", 48 g), `lbs`, `qts` and `tbsps`, sizes before a unit ("large
    cloves"), words after one ("cup, divided", "Tbsp (25 g)"), and cans, whether or not they give
    their weight (decided above). "large eggs" counts large ones. Count units gain stick, extra
    large, jumbo and lemon, and the keys `size` and `pack`; a canned form gains `undrained`, which
    chickpeas and carrots give. Measured on 2026-12-24 on the 1,461 public recipes, with a scratch
    program over `crates/core` that first gave step 16's numbers again: of the 5,635 lines that
    reach an ingredient, those with grams went from 4,789 to 4,910, and none lost its grams. Also
    the tests on Windows, where the gate does not run: `balaena`'s usage lines named the file run,
    `balaena.exe`, and a clone with Git for Windows' line endings failed tests that compare files.
    Done, with the tests in the rules above; every test passed on Windows on 2026-12-24.
18. **The names recipes use most.** 57 ingredients, making 86 with 110 forms: nearly every name on
    20 or more of the 1,461 recipes' lines that USDA has a food for and that means one food, with
    fresh ginger, ground ginger and ground cloves. Extra virgin olive oil, red onion and yellow
    onion are Foundation foods, the first forms that are not SR Legacy's. Their organisms follow
    step 11's order: 28 from Foundation foods and 17 from Wikidata (15 more pins, 35 in all), and 12
    have none, as USDA's name does not say which species, or it is a mix. "melted butter" and its
    like are aliases of butter, and a word for a state is read in a name and a note (decided above).
    Measured on 2026-12-24 as step 17 was: of the 13,858 lines, those that reach an ingredient went
    from 5,635 to 8,323, and those with grams from 4,910 to 7,129; none lost its ingredient or its
    grams. Recipes answering vegan no went from 611 to 736, and yes from none to 6. Done, with the
    tests in the rules above.
19. **Cream as poured, and eight more names.** `if_named` (decided above), and tamari, tahini, lime,
    avocado, russet potato, chives, cake flour and salted butter, making 94 ingredients with 119
    forms, and two more pins, 37 in all. Count units gain lime ("lime yields", so `@lime juice{1}`
    is the juice of one) and avocado (USDA's 201 g), and small, medium and large gain the names
    "potato small", "potato medium" and "potato large", as USDA writes the sizes of eight potatoes.
    Measured on 2026-12-24 as step 17 was: of the 13,858 lines, those that reach an ingredient went
    from 8,323 to 8,455, and those with grams from 7,129 to 7,250; none lost its ingredient or its
    grams. Of the 68 lines of heavy cream weighed from 120 to 238 g a cup, 60 have one number and 8,
    in millilitres or teaspoons, a range about 1% wide; 20 lines of walnuts and one of cream cheese
    are narrower too. Recipes answering vegan no went from 736 to 739, and yes from 6 to 8. Done,
    with the tests in the rules above.
20. **Seven more names, and onions by colour.** Strawberries, raisins, sesame seeds, sesame oil,
    white pepper, cauliflower and almonds, making 101 ingredients with 129 forms, and no new pin;
    tahini is now made from sesame seeds. The count unit onion (decided above). Measured on
    2026-12-25 as step 17 was: of the 13,858 lines, those that reach an ingredient went from 8,455
    to 8,560, and those with grams from 7,250 to 7,367, 31 of them whole red and yellow onions; no
    line lost or changed its ingredient or its grams. Recipes answering vegan yes went from 8 to 12,
    and no stayed 739. Done, with the tests in the rules above.
21. **The first layer, checked against itself.** The 129 foods the ingredients link to, by the two
    rules above. It found one food with no energy, extra virgin olive oil (decided above), in 25
    lines of 21 public recipes, and 36 portions no unit read, as the red and yellow onions' had
    been. Twelve count units now read 22 of them, a pat of butter, a block of tofu and a lemon wedge
    among them; the other 14 are listed with their reasons. Measured on 2026-12-25 as step 17 was:
    lines with grams went from 7,367 to 7,368, and none lost its ingredient or its grams; a cup of
    extra virgin olive oil went from 214.6 g to 216 g. Done, with the tests in the rules above.
22. **The second layer, the names.** Each word of each alias was read against USDA's names for its
    ingredient's foods, and no alias was found to name another food. What was missing was names with
    words for how the food is prepared, now read (decided above). Measured on 2026-12-25 as step 17
    was: of the 13,858 lines, those that reach an ingredient went from 8,560 to 8,896, and those
    with grams from 7,368 to 7,622; no line lost or changed its ingredient or its grams, and the
    names newly read were each reviewed. Recipes answering vegan yes went from 12 to 13, and no from
    739 to 756. Done, with the tests in the rules above.
23. **The third layer, how a line is read.** A tin, a size in a name or a note, `each` and items, a
    packed cup, and an amount written "¾" or "2 to 3" (all decided above). Measured on 2026-12-25 as
    step 17 was: of the 13,858 lines, those that reach an ingredient went from 8,896 to 8,925, and
    those with grams from 7,622 to 7,671; the grams of no line changed, and four lines lost theirs,
    the cans of tomatoes. Recipes answering vegan yes stayed 13, and no went from 756 to 757. The
    grams were checked against the recipes' own too: 32 lines give grams beside a volume or a count,
    and VBCI's are 1.01 times theirs at the median, within a tenth for 25 of them and a quarter for
    31; the last is 1.5 tsp of cinnamon, 3.9 g to the recipe's 3. Done, with the tests in the rules
    above.
24. **The fourth layer, what a recipe is told: names of foods from animals.** `diet/names.toml`
    lists them, and the words that may stand beside one (decided above). Measured on 2026-12-25 as
    step 17 was: of the 1,428 recipes with a line, those answering vegan no went from 757 to 923,
    and vegetarian no from none to 130; vegan yes stayed 13 and vegetarian yes 28, and no line's
    food or grams changed. 515 lines are told so, by 233 names, each read by eye. Of the 72 recipes
    that call themselves vegan, 5 answer no, each for a food its own text gives: butter, parmesan,
    egg, and double cream; of the 125 that call themselves vegetarian, 1 does, for oyster sauce.
    Done, with the tests in the rules above.
25. **The fourth layer, what a recipe is told: optional lines and timers** (decided above). Measured
    on 2026-12-25 as step 17 was: 21 of the 24 recipes cooklang refused, each for a timer, are now
    analysed, and 3 are refused still, for a timer in a food's unit; so 1,448 recipes have a line,
    14,031 in all, and no line of the others changed. Ten answer better for leaving out an optional
    line, five for vegan and six for vegetarian, one of them for both. In all, vegan is no for 928,
    unknown for 506 and yes for 14, each of whose lines was read by eye; vegetarian is no for 129,
    unknown for 1,286 and yes for 33. Done, with the tests in the rules above.
26. **The next names recipes use most.** 84 ingredients, making 185 with 220 forms, and 8 new pins;
    twelve count units, each one whole item USDA names by its food (a date, a jalapeño's "pepper",
    a leek), the size extra small, a broccoli spear and a bar of white chocolate. Orange juice,
    cider vinegar and peanut butter are now made from ingredients VBCI has. Worcestershire sauce, wine, chocolate, molasses
    and hot sauce are read and weighed, and their diet stays unknown, as USDA's names do not say
    what is in them. Measured on 2026-12-25 as step 17 was: of the 14,031 lines, those that reach an
    ingredient went from 9,043 to 10,221, and those with grams from 7,779 to 8,545; no line lost or
    changed its ingredient, and three changed their grams, the cups of tomatoes (decided above).
    Vegan yes went from 14 recipes to 43 and vegetarian yes from 33 to 71, each newly yes read line
    by line; no answer became no, or left it. Done, with the tests in the rules above.

27. **Names of several foods.** `names.toml`: 15 entries with 33 names, from oil and ginger to
    lettuce, each read as every ingredient it may mean (decided above); and 22 ingredients they need,
    making 207 with 247 forms: three oils, fresh yeast, whole cloves, orange bell pepper, five
    lettuces, two corns, six yogurts, deglet noor dates and two mints. One new pin, spearmint;
    peppermint's organism is none, as its Wikidata item gives no NCBI id. Three count units: an ear
    of corn, a cake of yeast and a container, a pack. Measured on 2026-12-25 as step 17 was: of the 14,031 lines,
    those that reach an ingredient went from 10,221 to 10,515, 271 of them by a shared name, and
    those with grams from 8,545 to 8,734; no line lost or changed its ingredient or its grams, and
    one of sour cream, in 16-oz containers, gained them. Vegan yes went from 43 recipes to 50 and vegetarian yes
    from 71 to 82, each newly yes read line by line; no answer became no, or left it. Done, with the
    tests in the rules above.
28. **The next names recipes use most, meats among them.** 169 ingredients, making 376 with 447
    forms: cheeses, milks and creams, chicken and bacon, broths and sauces, rice, pasta and
    cornmeal, breads, chocolate, fruit, vegetables, beans, nuts, seeds and drinks. `names.toml` goes
    from 15 entries to 55, with 105 names, from "rice" and "mozzarella" to "dark chocolate". Seven
    new pins, 53 in all; eight count units of whole items, from a tortilla to a fig, and an
    envelope of gelatin, a pack. Wines, their vinegars and grapeseed oil are now made from grapes,
    and cinnamon, mustard powder, coconut oil and pumpkin puree from ingredients VBCI has. Measured on 2026-12-25
    as step 17 was: of the 14,031 lines, those that reach an ingredient went from 10,515 to 11,348,
    276 of them by a shared name, and those with grams from 8,734 to 9,372; no line lost its
    ingredient or its grams, and 50 of "oil" gained sunflower oil among what they may mean. Vegan
    yes went from 50 recipes to 67 and vegetarian yes from 82 to 113, each newly yes read line by
    line; no answer became no, or left it. Done, with the tests in the rules above.
29. **Lines that give a choice.** "Parsley or cilantro", "red or yellow bell pepper" and "peanut oil
    (or vegetable oil)" are each food they name (decided above), and `names.toml` lists 35 names that
    are complete beside another. Measured on 2026-12-25 as step 17 was: of the 14,031 lines, 329 give a
    choice in their name; 123 of them now reach their ingredients, 105 with grams. Of the other 206,
    4 may be cut short, 4 are in a state VBCI has no form for, and the rest name a food it lacks, such
    as cognac or jam, or say more than names. Lines that reach an ingredient
    went from 11,348 to 11,471, and those with grams from 9,372 to 9,477; no other line changed.
    Vegan yes went from 67 recipes to 70 and vegetarian yes from 113 to 122, each newly yes read line
    by line; no answer became no, or left it. Done, with the tests in the rules above.
30. **Foods USDA lacks.** `without_usda.toml`: 34 foods by 85 names, 26 of them vegan and 8 unknown
    with why (decided above), and the labels "vegan" and "vegetarian". Measured on 2026-12-25 as
    step 17 was: of the 2,560 lines that reach no ingredient, 312 now have an answer or a reason, 272
    by a food's name and 40 by a label; no line lost or changed its ingredient or its grams. Vegan
    yes went from 70 recipes to 84 and vegetarian yes from 122 to 141, each newly yes read line by
    line; no answer became no, or left it. Done, with the tests in the rules above.
31. **One answer for wine and its vinegars.** Red wine vinegar is unknown for both diets, by an
    exception, as wine and the other wine vinegars are (24, above). Of the 1,461 recipes, vegan yes
    went from 84 to 80 and vegetarian yes from 141 to 134, each by a line of red wine vinegar or of
    plain vinegar; no other recipe's answer changed, and no line's ingredient or grams. Balsamic
    vinegar stayed yes by its USDA category, whose name says nothing of wine, until step 36. Done, with
    `a_wine_and_its_vinegars_have_one_answer`.
32. **Everyday names still unread.** 43 ingredients, from margarine, arborio rice and tomatillos to
    pie crust, jam and tempeh, none of them a meat, with one more pin, 54 in all; sage is now
    `dried-sage`. Five more forms: green beans, broccoli and raspberries frozen, broccoli cooked and
    pineapple canned. More names for 16 ingredients, such as toasted pine nuts and lemon wedges;
    "bread" as a shared name; and a count unit, so that `@pie crust{1}` is 173 g. `without_usda.toml`
    gains 22 foods, lime zest and panko among them, and 10 kinds (26 to 28, above): 66 entries by
    152 names, 52 of them vegan and 14 unknown. Measured on 2026-12-25 as step 17 was: lines that
    reach an ingredient went from 11,471 to 11,660, those with grams from 9,477 to 9,588, and those
    of foods without a USDA food from 312 to 446; no line lost its food, its grams or what it is
    told. Vegan yes went from 80 recipes to 95 and vegetarian yes from 134 to 151, each newly yes read
    line by line; no answer became no, or left it. Done, with the tests in the rules above.
33. **What to check in an unknown answer.** `diet/checks.toml`, 74 foods in 26 checks, and
    `vegan_if` and `vegetarian_if` in `without_usda.toml` and `diet/names.toml`, whose dairy names are
    now three groups: cheeses, milk and cream, and what is sweetened (29, above). A report lists them
    under its diet table. Measured on 2026-12-25 as step 17 was: no line, and no answer, changed. Of
    the 435 recipes unknown for vegan, 106 are settled by their list alone, 73 of them by one check;
    319 also name a food VBCI does not know, which the list says; and 10 name no ingredient. For
    vegetarian, of 1,178: 410, 205 of them by one check; 758; and 10. Done, with the tests in the
    rules above.
34. **What is read past in a name.** The rules above (30-33). Measured on 2026-12-25 as step 17 was:
    156 more lines are read, 81 with a food and the rest by their diet answer alone, and lines with
    grams went from 9,588 to 9,658. Vegan yes went from 95 recipes to 102 and vegetarian yes from 151
    to 156, with the recipes 33 took back counted; those their list alone settles went from 106 to 119
    and from 410 to 448. No line that had a food has another, but those drained. Done, with the tests
    in the rules above.
35. **Foods that alone kept a recipe from its answer.** 36 ingredients, none of them meat, from red
    potatoes, plantains and pomegranate to pita, phyllo and refried beans; 53 foods USDA lacks and 12
    names for several; more names for 29 ingredients; and seven count units, so that a burger bun or
    a plantain has a weight. Four plants are pinned from Wikidata. Measured on 2026-12-25 as step 17
    was: 242 more lines are read, 95 with a USDA food, and lines with grams went from 9,658 to 9,725.
    Vegan yes went from 102 recipes to 127 and vegetarian yes from 156 to 185; no recipe lost one,
    and one more is told no, for its butter. Those one unread line keeps from a vegan answer went
    from 152 to 90. No line that had a food has another food or other grams. Done, with the tests in
    the rules above.
36. **Ketchup and balsamic vinegar.** Two exceptions, each with what to check. Measured on 2026-12-25
    as step 17 was: vegan yes went from 127 recipes to 125 and vegetarian yes from 185 to 182, each by
    balsamic vinegar; no other answer, and no line, changed. Done, with
    `a_wine_and_its_vinegars_have_one_answer`.
37. **Three foods by their labels, and a can written `{15%oz%can}`.** Peanut butter, hummus and canned
    kidney beans, with what to check; and a weight and a pack with a `%` between them are read, as
    such a line of kidney beans was taken for dry ones. Measured on 2026-12-25 as step 17 was: two
    recipes with peanut butter went from yes to unknown, for both diets, so vegan yes is 123 and
    vegetarian yes 180; ten lines have grams that had none, two of them a food too, and one is of the
    canned form, not the dry. Done, with `the_diet_fixtures_hold`,
    `a_line_in_cans_is_of_the_canned_form` and `a_pack_that_gives_its_weight_is_weighed_by_it`.
38. **A note beside a yes.** `[[note]]` in `diet/checks.toml`, `gold.diet_note` in the export, and a
    list in a report under what there is to check. Measured on 2026-12-25 as step 17 was: no line,
    and no answer, changed; 46 recipes' reports have the note, five of them yes for both diets. Done,
    with the tests in the rules above.
39. **The command renamed.** `balaena` is `vbci`: the binary, its package and `crates/vbci`. What it
    prints is the same but for its name. Done, with the command line's tests, which run it as built.
40. **Navy and white beans by their labels.** A note on canned navy beans. Measured on 2026-12-25 as
    step 17 was: nothing changed, as none of the recipes names navy beans. Done, with
    `canned_beans_a_few_makes_of_which_hold_sugar_say_so`.

**Later:** the rest of farm reference data. A grower's weight per bunch or head comes from harvests
that record both a count and a weight, so it is measured, not typed; the 2026-10-11 search found
none stored in farmOS, Open Food Network, LiteFarm, FarmBot or Growstuff. Harvests are operational
data, so they wait for its design. Interchange through farmOS's JSON:API and the Data Food
Consortium's, which Open Food Network uses. Growstuff's crops carry GBIF and Wikidata ids and nest
under a parent crop, and AGROVOC links GBIF. A crop more than one step below its ingredient's
organism, such as a cultivar under a variety, is refused until a rule for it is decided. Olive and
rice crops wait for a USDA food for each as harvested. A note with any word but those for size,
state and preparation narrows a line's portions only where its words are in their texts as one run
in their order: `@onion{1}(2)` names "medium (2-1/2" dia)". In the 1,461 recipes, 2,099 lines of
VBCI's ingredients are still without grams after step 37: 1,011 have no amount, salt's and black
pepper's most; 242 are measures of a food USDA has in another grain or size, salts' most; 149 are in
a `pinch`, 87 of them of salt, which USDA has no portion of; 36 have an amount in words ("to taste")
or as cooklang and VBCI read none ("1x400 g"); and most of the rest are in a unit USDA does not
weigh the food in, such as a small shallot, a bunch of cilantro or a cup of cashews. A size given as
a line's unit wins over its name's unit: `@garlic cloves{2%large}` has no grams, as garlic has no
portion in `large`. A weight in parentheses after a unit ("1 cup (198 g)") is not read: the unit is
weighed by USDA's portion. A heaped or rounded spoon is not read. An ounce is of mass, of an oil
too. A pack is read by a weight alone, not by a volume ("12-fl-oz can"). The name "pepper" reads as
black pepper, so `@pepper{1}`, a bell pepper, has no grams. A note is not read for the diet:
`@sausages{4}(vegetarian)` answers no. The largest gap is still names: 2,197 of the 14,031 lines
reach no ingredient. Of them 675 have a diet answer all the same, a review's, a label's or that of a
food in any form, and 239 are told no by their names; the other 1,283 are each few of a name: other
dishes ("mexican burrito"), what is no food ("parchment paper"), and foods such as crusty bread,
mashed potatoes, crackers and amaretto. A shared name in a state only some of its foods
have, such as "dried ginger" or "dried mint", has no food.

### Grades

Tentzhen's grades, where they apply: a USDA value is `trusted`, an entry per pinned dataset in a
trusted base; a farm's own lab result is `measured`; a fuzzy match or a portion borrowed from
another food is `unknown` until someone reviews it; a derived number takes the weakest grade of
what it rests on. Step 9 shows how each number was reached, not a grade: it uses no fuzzy match
and borrows no portion from another food, so of the grades above only `trusted` could apply.

### Open

- Whether bare FoodOn ids may sit in CC0 records: `unknown`.
- The license of the Open Food Facts ingredients taxonomy: `unknown`.
- USDA asks to be told about a product that uses FoodData Central's data (its terms, quoted in
  `sources.toml`): a step on Jon's account, once VBCI ships one.
- A crate published for others to depend on would pass its `=` pins on to them. How to pin one is
  decided if a crate is ever published.
