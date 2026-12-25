//! Step 1 of the word list: keep only the pairs we care about.
//!
//! `count VOCAB < 2-00000-of-00047.gz > counts.tsv`
//!
//! Google Books n-gram files are huge, so this streams one file and keeps
//! counts from recent books for pairs where both words are in the vocabulary.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, BufWriter, Write};

/// Older books use words people no longer type.
const FIRST_YEAR: u32 = 1990;
/// Pairs seen less often than this per file are noise.
const MIN_COUNT: u64 = 40;
/// Pieces the source splits off words, needed to rebuild "I'm" and "don't".
const PIECES: [&str; 9] = ["_START_", "n't", "'s", "'m", "'re", "'ve", "'ll", "'d", "not"];

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let vocab_path = args.next().ok_or_else(|| io::Error::other("usage: count VOCAB < file.gz"))?;
    let vocab_text = std::fs::read_to_string(vocab_path)?;
    let mut vocab: HashSet<String> = vocab_text.lines().map(str::to_lowercase).collect();
    vocab.extend(PIECES.iter().map(|p| (*p).to_lowercase()));

    let mut input = BufReader::with_capacity(1 << 20, flate2::read::MultiGzDecoder::new(io::stdin().lock()));
    let mut counts: HashMap<String, u64> = HashMap::new();
    let mut line = Vec::new();
    let mut key = String::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let Ok(text) = std::str::from_utf8(&line) else { continue };
        let Some((gram, years)) = text.trim_end().split_once('\t') else { continue };
        // Tagged duplicates look like "book_NOUN"; the plain form is counted too.
        if gram.replace("_START_", "").contains('_') {
            continue;
        }
        key.clear();
        key.extend(gram.chars().flat_map(char::to_lowercase));
        if !key.split(' ').all(|w| vocab.contains(w)) {
            continue;
        }
        let recent: u64 = years
            .rsplit('\t')
            .filter_map(|cell| {
                let mut parts = cell.split(',');
                Some((parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u64>().ok()?))
            })
            .take_while(|(year, _)| *year >= FIRST_YEAR)
            .map(|(_, count)| count)
            .sum();
        if recent > 0 {
            *counts.entry(key.clone()).or_insert(0) += recent;
        }
    }
    let mut out = BufWriter::new(io::stdout().lock());
    for (gram, count) in counts {
        if count >= MIN_COUNT {
            writeln!(out, "{gram}\t{count}")?;
        }
    }
    out.flush()
}
