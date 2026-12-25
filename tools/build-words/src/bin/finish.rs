//! Step 2 of the word list: turn counts into the file the guesser ships with.
//!
//! `finish SPELLINGS NAMES LISTS_DIR ONE_WORD.tsv TWO_WORD.tsv WORDS OUT.bin`
//!
//! The layout of the output is described in `crates/words/src/data.rs`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

/// How much a stored cost byte is worth, in natural-log units.
const COST_STEP: f64 = 0.08;
/// Weight of the word-pair statistics against the single-word ones.
const PAIR_WEIGHT: f64 = 0.85;
/// A pair is stored only if it makes the word at least this much likelier.
const MIN_GAIN: f64 = 1.5;
/// Pairs rarer than this in the source are left out.
const MIN_PAIR_COUNT: f64 = 3000.0;
/// Fiction writes "do not" and "don't", but the source merges both.
const SHORT_FORM_SHARE: f64 = 0.7;

const NOT_FORMS: [(&str, &str); 18] = [
    ("don't", "do"), ("didn't", "did"), ("doesn't", "does"), ("can't", "can"), ("couldn't", "could"),
    ("won't", "will"), ("wouldn't", "would"), ("isn't", "is"), ("wasn't", "was"), ("aren't", "are"),
    ("weren't", "were"), ("haven't", "have"), ("hasn't", "has"), ("hadn't", "had"),
    ("shouldn't", "should"), ("needn't", "need"), ("mustn't", "must"), ("mightn't", "might"),
];
const SUFFIX_FORMS: [(&str, &[&str]); 6] = [
    ("'m", &["i"]),
    ("'re", &["you", "we", "they", "who"]),
    ("'ve", &["i", "you", "we", "they", "should", "would", "could"]),
    ("'ll", &["i", "you", "we", "they", "he", "she", "it", "that", "there"]),
    ("'d", &["i", "you", "we", "they", "he", "she", "it"]),
    ("'s", &["he", "she", "it", "that", "what", "there", "here", "where", "who", "let", "how"]),
];

struct Counts {
    one: HashMap<String, f64>,
    two: HashMap<(String, String), f64>,
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [spellings, names, lists, one, two, wanted, out] = args.as_slice() else {
        return Err(io::Error::other("usage: finish SPELLINGS NAMES LISTS ONE TWO WORDS OUT"));
    };
    let wanted: usize = wanted.parse().map_err(io::Error::other)?;
    let blocked = read_list(&Path::new(lists).join("blocked.txt"))?;
    let extra = read_list(&Path::new(lists).join("extra.txt"))?;
    let spelling = choose_spellings(&fs::read_to_string(spellings)?, &fs::read_to_string(names)?);

    let mut counts = read_counts(one, two)?;
    add_short_forms(&mut counts);
    let mut spelling = spelling;
    for line in &extra {
        if let Some((word, like)) = line.split_once(' ') {
            let borrowed = counts.one.get(like).copied().unwrap_or(0.0) * 0.5;
            let entry = counts.one.entry(word.to_owned()).or_insert(0.0);
            *entry = entry.max(borrowed);
            spelling.insert(word.to_owned(), word.to_owned());
        }
    }

    let blocked: HashSet<&str> = blocked.iter().map(String::as_str).collect();
    let mut ranked: Vec<(&str, f64)> = counts
        .one
        .iter()
        .filter(|(w, _)| spelling.contains_key(*w) && !blocked.contains(w.as_str()))
        .filter(|(w, _)| w.len() > 1 || matches!(w.as_str(), "a" | "i"))
        .filter(|(w, _)| w.chars().all(|c| c.is_ascii_lowercase() || c == '\''))
        .map(|(w, c)| (w.as_str(), *c))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    ranked.truncate(wanted);
    let total: f64 = ranked.iter().map(|(_, c)| c).sum();
    let id: HashMap<&str, usize> = ranked.iter().enumerate().map(|(i, (w, _))| (*w, i)).collect();

    // Row 0 is "start of a sentence"; row n+1 is word n.
    let mut rows: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
    for ((first, second), count) in &counts.two {
        let row = if first == "_start_" { Some(0) } else { id.get(first.as_str()).map(|i| i + 1) };
        if let (Some(row), Some(next)) = (row, id.get(second.as_str())) {
            rows.entry(row).or_default().push((*next, *count));
        }
    }

    let mut bytes = b"WRD1".to_vec();
    let mut pairs: Vec<u8> = Vec::new();
    let mut index: Vec<u32> = vec![0];
    let mut stored: u32 = 0;
    for row in 0..=ranked.len() {
        let mut entries = rows.remove(&row).unwrap_or_default();
        entries.sort_by_key(|(next, _)| *next);
        let row_total: f64 = entries.iter().map(|(_, c)| c).sum();
        for (next, count) in entries {
            let single = ranked[next].1 / total;
            let mixed = PAIR_WEIGHT * count / row_total + (1.0 - PAIR_WEIGHT) * single;
            if count >= MIN_PAIR_COUNT && mixed / single >= MIN_GAIN {
                pairs.extend(u16::try_from(next).map_err(io::Error::other)?.to_le_bytes());
                pairs.push(cost_byte(mixed));
                stored += 1;
            }
        }
        index.push(stored);
    }
    bytes.extend(u32::try_from(ranked.len()).map_err(io::Error::other)?.to_le_bytes());
    bytes.extend(stored.to_le_bytes());
    for (word, count) in &ranked {
        let shown = &spelling[*word];
        bytes.push(u8::try_from(shown.len()).map_err(io::Error::other)?);
        bytes.extend(shown.as_bytes());
        bytes.push(cost_byte(count / total));
    }
    for start in index {
        bytes.extend(start.to_le_bytes());
    }
    bytes.extend(pairs);
    fs::write(out, &bytes)?;
    println!("{} words, {stored} pairs, {} bytes", ranked.len(), bytes.len());
    Ok(())
}

fn cost_byte(p: f64) -> u8 {
    ((-p.ln() / COST_STEP).round()).clamp(0.0, 255.0) as u8
}

fn read_list(path: &Path) -> io::Result<Vec<String>> {
    Ok(fs::read_to_string(path)?.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(str::to_owned).collect())
}

/// Lower-case spelling wins: "will" over "Will", but "Monday" stays "Monday".
fn choose_spellings(words: &str, names: &str) -> HashMap<String, String> {
    let mut chosen: HashMap<String, String> = HashMap::new();
    for word in words.lines().chain(names.lines()) {
        let key = word.to_lowercase();
        let is_lower = key == word;
        let entry = chosen.entry(key).or_insert_with(|| word.to_owned());
        if is_lower {
            *entry = word.to_owned();
        }
    }
    // Also listed as a letter of the alphabet, but nobody means that.
    chosen.insert("i".to_owned(), "I".to_owned());
    chosen
}

fn read_counts(one: &str, two: &str) -> io::Result<Counts> {
    let mut counts = Counts { one: HashMap::new(), two: HashMap::new() };
    for line in BufReader::new(fs::File::open(one)?).lines() {
        if let Some((word, count)) = split_count(&line?) {
            *counts.one.entry(word).or_insert(0.0) += count;
        }
    }
    for line in BufReader::new(fs::File::open(two)?).lines() {
        if let Some((pair, count)) = split_count(&line?)
            && let Some((a, b)) = pair.split_once(' ')
            && count >= MIN_PAIR_COUNT
        {
            *counts.two.entry((a.to_owned(), b.to_owned())).or_insert(0.0) += count;
        }
    }
    Ok(counts)
}

fn split_count(line: &str) -> Option<(String, f64)> {
    let (gram, count) = line.split_once('\t')?;
    Some((gram.to_owned(), count.parse().ok()?))
}

/// The source splits "I'm" into "I" and "'m", and writes "don't" as "do not".
/// This puts the short forms back, with their neighbours.
fn add_short_forms(counts: &mut Counts) {
    let mut before: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    let mut after: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    let ends: HashSet<&str> = NOT_FORMS.iter().map(|(_, b)| *b).chain(SUFFIX_FORMS.iter().flat_map(|(_, b)| b.iter().copied())).collect();
    let starts: HashSet<&str> = SUFFIX_FORMS.iter().map(|(s, _)| *s).chain(["not"]).collect();
    for ((a, b), c) in &counts.two {
        if ends.contains(b.as_str()) {
            before.entry(b.clone()).or_default().push((a.clone(), *c));
        }
        if starts.contains(a.as_str()) {
            after.entry(a.clone()).or_default().push((b.clone(), *c));
        }
    }
    let mut join = |short: String, base: &str, tail: &str, share: f64| {
        let Some(joined) = counts.two.get(&(base.to_owned(), tail.to_owned())).map(|c| c * share) else { return };
        let base_total = counts.one.get(base).copied().unwrap_or(joined).max(1.0);
        let tail_total = counts.one.get(tail).copied().unwrap_or(joined).max(1.0);
        for (prev, c) in before.get(base).into_iter().flatten() {
            counts.two.insert((prev.clone(), short.clone()), c * joined / base_total);
        }
        for (next, c) in after.get(tail).into_iter().flatten() {
            counts.two.insert((short.clone(), next.clone()), c * joined / tail_total);
        }
        counts.one.insert(short, joined);
    };
    for (short, base) in NOT_FORMS {
        join(short.to_owned(), base, "not", SHORT_FORM_SHARE);
    }
    for (tail, bases) in SUFFIX_FORMS {
        for base in bases {
            join(format!("{base}{tail}"), base, tail, 1.0);
        }
    }
}
