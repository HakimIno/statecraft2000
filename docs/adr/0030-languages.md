# 0030 • The interface in several languages

**Implemented, awaiting review.** Extends
[0028](0028-own-interface.md) and [0011](0011-client-dependencies.md). The
project owner asked for Thai, room for more languages, and wording that players
understand at once and that stays consistent.

About 400 sentences were written into the client's code, put together from
fragments such as "in " and "3 days". No other language can follow that word
order, and Thai puts no spaces between words.

## Decision

1. **Every sentence a player reads has a key** and an entry in
   [en.toml](../../apps/client/lang/en.toml) and
   [th.toml](../../apps/client/lang/th.toml). The files are embedded in the
   client. `t!("time.days", n = 3)` looks one up and fills in its `{names}`.
   An entry is a whole sentence, so each language orders its own words.
2. **Plurals** are an entry with `one` and `other`, chosen by `{n}`. Thai needs
   one form.
3. **The simulation knows no language.** It gives reasons, facts and names as
   data. The client also translates the names in scenario files: milestones and
   the material. A name without an entry shows as the scenario writes it.
4. **Logs, captures' records, options and developer measurements stay in
   English.** A failed save tells the player what to do and logs the technical
   reason.
5. **Lines break between words** found by `icu_segmenter` 2.4 with its Thai
   dictionary. The list `terms.together` names compounds the dictionary would
   split, and a figure keeps its unit.
6. **The player picks the language** on the start screen or in the game menu. It
   changes at once and is stored in `settings.toml` beside the save slots, not
   in a save. The first start is in English. `--lang en|th` overrides it, and captures use only
   that option.
7. **Years stay in the common era** in Thai as well, because the game is about
   the years 2000 to 2021.

`toml` was already in the workspace. `icu_segmenter` (Unicode-3.0 licence) is
new in the client and in the workspace.

## Wording

Short, whole sentences that say what to do next. One word for one thing:

| English | Thai |
| --- | --- |
| Nation | ประเทศ |
| Treasury (page, money) | การคลัง, เงินคลัง |
| Home, household | บ้าน, ครัวเรือน |
| Houses, apartments, towers | บ้านเล็ก, อพาร์ตเมนต์, ตึกสูง |
| Shops, offices, industry | ร้านค้า, สำนักงาน, โรงงาน |
| Developer, firms | เอกชน |
| Zone, clear zones | เขต, ล้างเขต |
| Lot, cell | แปลง, ช่อง |
| Permit fee | ค่าใบอนุญาต |
| Construction material | วัสดุก่อสร้าง |
| Works, public crew | โครงการรัฐ, ทีมก่อสร้างของรัฐ |
| Clinic and hospital staff | ค่าบุคลากร |
| Relocation grant | เงินช่วยย้ายเข้า |
| Living standard | ความเป็นอยู่ |
| Town, City, Metropolis | เมือง, นคร, มหานคร |
| Term | วาระ |

## Adding a language

Add a file with the same keys, a line for it in
[lang.rs](../../apps/client/src/lang.rs), and its way of writing a rank in
`words::place`. Tests then check that every key and `{name}` is there, that
the code and the files name the same sentences, that the font has every
character, and that no text runs into another or out of its panel or button on
any page, tool card, menu or report.

## Consequences

- Google Sans also has Vietnamese, Greek, Cyrillic, Lao, Khmer, Devanagari and
  Tamil. Chinese, Japanese, Korean and Burmese need another font. Lao, Khmer
  and Burmese need a look at how their lines break.
- Arabic and Hebrew need text and layout from right to left, which the toolkit
  does not have.
- Languages with more than two plural forms, such as Russian, need more forms
  than `one` and `other`.
- The client's normal dependency tree goes from 119 to 136 crates.

## Alternatives

- **Fluent or gettext** solve plurals, gender and dates for many languages. Two
  languages need a table and a `replace`. The keys can move over if that
  changes.
- **`icu_segmenter`'s neural model** instead of the dictionary took 418 µs for a
  sentence against 6 µs and cut a word in half.
- **Zero-width spaces typed into the Thai file** need no library, but every
  translator would have to see and place them by hand.
