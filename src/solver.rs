use crate::char_counts::{CharCounts, PackedCounts};
use ahash::{AHashMap, AHashSet, RandomState};
use anyhow::Result;
use dashmap::{DashMap, DashSet};
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering as CmpOrdering;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};

#[cfg(target_arch = "wasm32")]
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug)]
pub struct Instant(f64);

#[cfg(target_arch = "wasm32")]
impl Instant {
    pub fn now() -> Self {
        Self(js_sys::Date::now())
    }
    pub fn elapsed(&self) -> Duration {
        let now = js_sys::Date::now();
        let millis = (now - self.0).max(0.0);
        Duration::from_millis(millis as u64)
    }
}

#[cfg(feature = "linguistic")]
use itertools::Itertools;

const VOWEL_MASK: u32 = (1 << 0) | (1 << 4) | (1 << 8) | (1 << 14) | (1 << 20) | (1 << 24); // a, e, i, o, u, y

#[inline]
fn fast_random_state() -> RandomState {
    RandomState::with_seeds(
        0x517cc1b727220a95,
        0x9e3779b97f4a7c15,
        0xbf58476d1ce4e5b9,
        0x94d049bb133111eb,
    )
}

#[inline]
fn fast_dashset<T: Eq + Hash>() -> DashSet<T, RandomState> {
    DashSet::with_hasher(fast_random_state())
}

/// Normalizes `raw` to lowercase ASCII alphabetic characters without heap allocation
/// in the common ASCII case, invoking `f` if the normalized word is non-empty.
#[inline]
fn with_normalized_word<R>(raw: &str, f: impl FnOnce(&str) -> R) -> Option<R> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b| b.is_ascii_lowercase()) {
        return Some(f(trimmed));
    }
    if trimmed.is_ascii() && trimmed.len() <= 128 {
        let mut buf = [0u8; 128];
        let mut len = 0usize;
        for &b in trimmed.as_bytes() {
            if b.is_ascii_alphabetic() {
                buf[len] = b.to_ascii_lowercase();
                len += 1;
            }
        }
        if len == 0 {
            return None;
        }
        // SAFETY: all bytes in `buf[..len]` are `b'a'..=b'z'`, valid UTF-8.
        let s = std::str::from_utf8(&buf[..len]).unwrap();
        return Some(f(s));
    }
    let normalized: String = trimmed
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_ascii_alphabetic())
        .collect();
    if normalized.is_empty() {
        None
    } else {
        Some(f(&normalized))
    }
}

#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    pub counts: CharCounts,
    pub packed: Option<PackedCounts>,
    pub pos_tags: u8,
    pub has_vowels: bool,
}

pub const POS_NOUN: u8 = 1 << 0;
pub const POS_VERB: u8 = 1 << 1;
pub const POS_ADJ: u8 = 1 << 2;
pub const POS_UNKNOWN: u8 = 1 << 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreMode {
    Average,
    Word,
    Adjusted,
}

pub struct Dictionary {
    pub words: Vec<Word>,
    pub frequency_map: AHashMap<String, usize>,
    pub frequency_hash: u64,
    word_set: AHashSet<String>,
}

impl Default for Dictionary {
    fn default() -> Self {
        Self::new()
    }
}

impl Dictionary {
    pub fn new() -> Self {
        Self {
            words: Vec::new(),
            frequency_map: AHashMap::with_hasher(fast_random_state()),
            frequency_hash: 0,
            word_set: AHashSet::with_hasher(fast_random_state()),
        }
    }

    pub fn add_words(&mut self, text: &str, min_length: usize) {
        for line in text.lines() {
            if line.len() >= min_length {
                self.add_single_word(line);
            }
        }
    }

    pub fn add_words_from_file(&mut self, path: &str, min_length: usize) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        self.add_words(&content, min_length);
        Ok(())
    }

    fn add_single_word(&mut self, line: &str) {
        with_normalized_word(line, |norm| {
            if !self.word_set.contains(norm) {
                let owned = norm.to_owned();
                self.word_set.insert(owned.clone());
                let counts = CharCounts::from_lowercase_ascii(owned.as_bytes());
                let packed = PackedCounts::try_from_counts(&counts);
                let pos_tags = Self::compute_pos_tags(&owned);
                let has_vowels = (counts.mask & VOWEL_MASK) != 0;

                self.words.push(Word {
                    text: owned,
                    counts,
                    packed,
                    pos_tags,
                    has_vowels,
                });
            }
        });
    }

    pub fn clear(&mut self) {
        self.words.clear();
        self.frequency_map.clear();
        self.frequency_hash = 0;
        self.word_set.clear();
    }

    pub fn contains_word(&self, word: &str) -> bool {
        with_normalized_word(word, |norm| self.word_set.contains(norm)).unwrap_or(false)
    }

    #[inline]
    pub fn compute_pos_tags(word: &str) -> u8 {
        let mut tags = 0u8;
        if word.ends_with("tion")
            || word.ends_with("ness")
            || word.ends_with("ment")
            || word.ends_with("ity")
            || word.ends_with("ism")
        {
            tags |= POS_NOUN;
        }
        if word.ends_with("ize") || word.ends_with("ise") || word.ends_with("ify") {
            tags |= POS_VERB;
        }
        if word.ends_with("ous")
            || word.ends_with("able")
            || word.ends_with("ible")
            || word.ends_with("ful")
            || word.ends_with("less")
        {
            tags |= POS_ADJ;
        }
        if word.ends_with("ing") {
            tags |= POS_VERB | POS_NOUN;
        }
        if word.ends_with("ed") {
            tags |= POS_VERB | POS_ADJ;
        }
        match word {
            "fast" | "quick" | "slow" | "red" | "blue" | "big" | "small" | "good" | "bad" => {
                tags |= POS_ADJ
            }
            "run" | "eat" | "sleep" | "go" | "see" | "take" | "make" | "work" => tags |= POS_VERB,
            "car" | "apple" | "dog" | "cat" | "house" | "book" | "time" | "man" | "world" => {
                tags |= POS_NOUN
            }
            _ => {}
        }
        if tags == 0 {
            tags = POS_UNKNOWN;
        }
        tags
    }

    pub fn set_frequencies(&mut self, frequencies: &str) {
        self.frequency_map.clear();
        let mut hasher = RandomState::with_seeds(1, 2, 3, 4).build_hasher();
        for (i, line) in frequencies.lines().enumerate() {
            let rank = i + 1;
            with_normalized_word(line, |word| {
                word.hash(&mut hasher);
                rank.hash(&mut hasher);
                if !self.frequency_map.contains_key(word) {
                    self.frequency_map.insert(word.to_owned(), rank);
                }
            });
        }
        self.frequency_hash = hasher.finish();
    }

    pub fn get_content_hash(&self) -> u64 {
        let mut hasher = RandomState::with_seeds(1, 2, 3, 4).build_hasher();
        for w in &self.words {
            w.text.hash(&mut hasher);
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverOptions {
    pub min_words: usize,
    pub max_words: usize,
    pub min_word_length: usize,
    pub max_word_length: usize,
    pub positive_regex: Option<Vec<String>>,
    pub negative_regex: Option<Vec<String>>,
    pub must_include: Option<Vec<String>>,
    pub include_any: Option<Vec<String>>,
    pub must_exclude: Option<Vec<String>>,
    pub max_solutions: usize,
    pub timeout_seconds: f64,
    pub min_score: Option<f64>,
    pub max_score: Option<f64>,
    pub score_mode: ScoreMode,
    pub linguistic_reorder: bool,
    pub frequent_first: bool,
    pub exhaustive: bool,
    /// Optional word-count ceiling for an otherwise exhaustive search.
    pub exhaustive_word_limit: Option<usize>,
    /// Disable both the timeout and solution-count cutoff while respecting all filters.
    pub unlimited_search: bool,
    pub use_cache: bool,
    pub no_consonants: bool,
    pub cache_dir: Option<std::path::PathBuf>,
    pub use_scoring: bool,
}

impl Default for SolverOptions {
    fn default() -> Self {
        Self {
            min_words: 1,
            max_words: 4,
            min_word_length: 1,
            max_word_length: 30,
            positive_regex: None,
            negative_regex: None,
            must_include: None,
            include_any: None,
            must_exclude: None,
            max_solutions: 100000,
            timeout_seconds: 30.0,
            min_score: None,
            max_score: None,
            score_mode: ScoreMode::Average,
            linguistic_reorder: false,
            frequent_first: false,
            exhaustive: false,
            exhaustive_word_limit: None,
            unlimited_search: false,
            use_cache: false,
            no_consonants: false,
            cache_dir: None,
            use_scoring: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct CacheEntry {
    results: Vec<Vec<String>>,
    max_words: usize,
    min_word_len: usize,
    exhaustive: bool,
    #[serde(default)]
    exhaustive_word_limit: Option<usize>,
    #[serde(default)]
    unlimited_search: bool,
    #[serde(default)]
    frequent_first: bool,
    #[serde(default)]
    frequency_hash: u64,
    dict_hash: u64,
}

/// Flat-array anagram equivalence class (inspired by David Andersen's `KeyGroups`),
/// storing all candidate words that share identical `PackedCounts` contiguously in `group_words`.
#[derive(Clone, Copy)]
struct FastGroup {
    packed: PackedCounts,
    mask: u32,
    len: u16,
    word_start: u32,
    word_len: u32,
}

/// Fallback anagram equivalence class for phrases exceeding `PackedCounts` per-letter bounds.
#[derive(Clone, Copy)]
struct FallbackGroup {
    counts: CharCounts,
    word_start: u32,
    word_len: u32,
}

struct SolveContext<'a> {
    options: &'a SolverOptions,
    solutions: &'a DashSet<Vec<String>, RandomState>,
    solutions_count: &'a AtomicUsize,
    timed_out_flag: &'a AtomicBool,
    start_time: Instant,
    pos_regex: &'a [Regex],
    neg_regex: &'a [Regex],
    include_any_set: Option<&'a AHashSet<String>>,
    exclude_set: &'a AHashSet<String>,
}

#[derive(Clone, Copy, PartialEq)]
struct DescScore(f64);

impl Eq for DescScore {}

impl PartialOrd for DescScore {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

impl Ord for DescScore {
    #[inline]
    fn cmp(&self, other: &Self) -> CmpOrdering {
        other.0.total_cmp(&self.0)
    }
}

pub struct Solver {
    pub dictionary: Dictionary,
    pub word_meta: AHashMap<String, u8>,
    cache: DashMap<String, CacheEntry, RandomState>,
}

impl Solver {
    pub fn new(dictionary: Dictionary) -> Self {
        Self {
            dictionary,
            word_meta: AHashMap::with_hasher(fast_random_state()),
            cache: DashMap::with_hasher(fast_random_state()),
        }
    }

    fn get_cache_key(&self, phrase: &str, must_include: &Option<Vec<String>>) -> String {
        let mut key_parts: Vec<u8> = phrase
            .bytes()
            .filter(|b| b.is_ascii_alphabetic())
            .map(|b| b.to_ascii_lowercase())
            .collect();
        key_parts.sort_unstable();
        let mut key = String::from_utf8(key_parts).unwrap();
        if let Some(inc) = must_include {
            let mut inc_sorted = inc.clone();
            inc_sorted.sort();
            key.push(':');
            key.push_str(&inc_sorted.join(","));
        }
        key
    }

    fn get_cache_path(&self, dir: &std::path::Path, key: &str) -> std::path::PathBuf {
        let mut hasher = RandomState::with_seeds(1, 2, 3, 4).build_hasher();
        key.hash(&mut hasher);
        let filename = format!("{:x}.json", hasher.finish());
        dir.join(filename)
    }

    fn parse_word_set(raw_list: &Option<Vec<String>>) -> AHashSet<String> {
        let mut set = AHashSet::with_hasher(fast_random_state());
        if let Some(list) = raw_list {
            for item in list {
                for token in item.split(|c: char| c.is_whitespace() || c == ',') {
                    with_normalized_word(token, |norm| {
                        set.insert(norm.to_owned());
                    });
                }
            }
        }
        set
    }

    pub fn solve(&self, phrase: &str, options: SolverOptions) -> Result<Vec<Vec<String>>> {
        let cache_key = self.get_cache_key(phrase, &options.must_include);
        let dict_hash = self.dictionary.get_content_hash();

        if options.use_cache {
            if let Some(entry) = self.cache.get(&cache_key) {
                let sufficient = if options.exhaustive {
                    entry.exhaustive
                        && match options.exhaustive_word_limit {
                            Some(limit) => entry.max_words >= limit,
                            None => entry.exhaustive_word_limit.is_none(),
                        }
                } else {
                    (entry.exhaustive && entry.max_words >= options.max_words)
                        || (entry.max_words >= options.max_words
                            && entry.min_word_len <= options.min_word_length)
                };

                let order_compatible = entry.exhaustive
                    || (entry.frequent_first == options.frequent_first
                        && (!options.frequent_first
                            || entry.frequency_hash == self.dictionary.frequency_hash));
                let complete_enough =
                    !options.unlimited_search || entry.exhaustive || entry.unlimited_search;
                if entry.dict_hash == dict_hash && sufficient && order_compatible && complete_enough
                {
                    let filtered = self.filter_results(entry.results.clone(), &options)?;
                    return Ok(filtered);
                }
            }

            if let Some(ref dir) = options.cache_dir {
                let path = self.get_cache_path(dir, &cache_key);
                if path.exists() {
                    if let Ok(data) = std::fs::read_to_string(&path) {
                        if let Ok(entry) = serde_json::from_str::<CacheEntry>(&data) {
                            let sufficient = if options.exhaustive {
                                entry.exhaustive
                                    && match options.exhaustive_word_limit {
                                        Some(limit) => entry.max_words >= limit,
                                        None => entry.exhaustive_word_limit.is_none(),
                                    }
                            } else {
                                (entry.exhaustive && entry.max_words >= options.max_words)
                                    || (entry.max_words >= options.max_words
                                        && entry.min_word_len <= options.min_word_length)
                            };

                            let order_compatible = entry.exhaustive
                                || (entry.frequent_first == options.frequent_first
                                    && (!options.frequent_first
                                        || entry.frequency_hash == self.dictionary.frequency_hash));
                            let complete_enough = !options.unlimited_search
                                || entry.exhaustive
                                || entry.unlimited_search;
                            if entry.dict_hash == dict_hash
                                && sufficient
                                && order_compatible
                                && complete_enough
                            {
                                self.cache.insert(cache_key.clone(), entry.clone());
                                let filtered = self.filter_results(entry.results, &options)?;
                                return Ok(filtered);
                            }
                        }
                    }
                }
            }
        }

        let results = self.run_solve(phrase, &options)?;

        if options.use_cache {
            let entry = CacheEntry {
                results: results.clone(),
                max_words: if options.exhaustive {
                    options.exhaustive_word_limit.unwrap_or(usize::MAX)
                } else {
                    options.max_words
                },
                min_word_len: if options.exhaustive {
                    0
                } else {
                    options.min_word_length
                },
                exhaustive: options.exhaustive,
                exhaustive_word_limit: options.exhaustive_word_limit,
                unlimited_search: options.unlimited_search,
                frequent_first: options.frequent_first,
                frequency_hash: self.dictionary.frequency_hash,
                dict_hash,
            };

            self.cache.insert(cache_key.clone(), entry.clone());

            if let Some(ref dir) = options.cache_dir {
                let path = self.get_cache_path(dir, &cache_key);
                if let Ok(data) = serde_json::to_string(&entry) {
                    let _ = std::fs::write(path, data);
                }
            }
        }

        Ok(results)
    }

    #[inline(always)]
    fn reached_solution_limit(options: &SolverOptions, solutions_count: &AtomicUsize) -> bool {
        !options.exhaustive
            && !options.unlimited_search
            && solutions_count.load(Ordering::Relaxed) >= options.max_solutions
    }

    #[inline]
    fn check_timeout_now(
        options: &SolverOptions,
        start_time: Instant,
        timed_out_flag: &AtomicBool,
    ) -> bool {
        if options.unlimited_search {
            return false;
        }
        if timed_out_flag.load(Ordering::Relaxed) {
            return true;
        }
        if start_time.elapsed() > Duration::from_secs_f64(options.timeout_seconds) {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    #[inline(always)]
    fn check_timeout_amortized(
        options: &SolverOptions,
        start_time: Instant,
        timed_out_flag: &AtomicBool,
        steps: &mut u32,
    ) -> bool {
        if options.unlimited_search {
            return false;
        }
        *steps = steps.wrapping_add(1);
        if (*steps & 0xFFF) == 0 {
            Self::check_timeout_now(options, start_time, timed_out_flag)
        } else {
            timed_out_flag.load(Ordering::Relaxed)
        }
    }

    fn filter_results(
        &self,
        raw: Vec<Vec<String>>,
        options: &SolverOptions,
    ) -> Result<Vec<Vec<String>>> {
        let pos_regex: Vec<Regex> = options
            .positive_regex
            .as_ref()
            .map(|v| {
                v.iter()
                    .map(|s| Regex::new(s))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        let neg_regex: Vec<Regex> = options
            .negative_regex
            .as_ref()
            .map(|v| {
                v.iter()
                    .map(|s| Regex::new(s))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();

        let exclude_set = Self::parse_word_set(&options.must_exclude);
        let include_any_owned = options
            .include_any
            .as_ref()
            .map(|_| Self::parse_word_set(&options.include_any));

        let solutions = fast_dashset();
        let solutions_count = AtomicUsize::new(0);

        #[cfg(not(target_arch = "wasm32"))]
        raw.into_par_iter().for_each(|sol| {
            if Self::reached_solution_limit(options, &solutions_count) {
                return;
            }
            let refs: Vec<&str> = sol.iter().map(String::as_str).collect();
            self.check_solution_strs(
                &refs,
                options,
                &solutions,
                &solutions_count,
                &pos_regex,
                &neg_regex,
                include_any_owned.as_ref(),
                &exclude_set,
                true,
            );
        });

        #[cfg(target_arch = "wasm32")]
        {
            let mut refs = Vec::new();
            for sol in &raw {
                if Self::reached_solution_limit(options, &solutions_count) {
                    break;
                }
                refs.clear();
                refs.extend(sol.iter().map(String::as_str));
                self.check_solution_strs(
                    &refs,
                    options,
                    &solutions,
                    &solutions_count,
                    &pos_regex,
                    &neg_regex,
                    include_any_owned.as_ref(),
                    &exclude_set,
                    true,
                );
            }
        }

        let mut final_results: Vec<Vec<String>> = solutions.into_iter().collect();
        self.sort_results(&mut final_results, options);
        Ok(final_results)
    }

    fn sort_results(&self, results: &mut Vec<Vec<String>>, options: &SolverOptions) {
        if results.len() <= 1 {
            return;
        }
        if options.use_scoring && !self.dictionary.frequency_map.is_empty() {
            let max_rank = self.dictionary.frequency_map.len() + 1;
            results.sort_by_cached_key(|sol| {
                let score = self.calculate_phrase_score(sol, options.score_mode, max_rank);
                (sol.len(), DescScore(score))
            });
        } else {
            results.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        }
    }

    fn run_solve(&self, phrase: &str, options: &SolverOptions) -> Result<Vec<Vec<String>>> {
        let start_time = Instant::now();
        let mut target_counts = phrase.parse::<CharCounts>().unwrap();

        let mut forced_words = Vec::new();
        if let Some(include) = &options.must_include {
            for raw_item in include {
                for s in raw_item.split(|c: char| c.is_whitespace() || c == ',') {
                    if let Some(s_norm) = with_normalized_word(s, str::to_owned) {
                        let counts = CharCounts::from_lowercase_ascii(s_norm.as_bytes());
                        if let Some(next) = target_counts.subtract(&counts) {
                            target_counts = next;
                            forced_words.push(s_norm);
                        } else {
                            return Ok(Vec::new());
                        }
                    }
                }
            }
        }

        let exclude_set = Self::parse_word_set(&options.must_exclude);
        let include_any_owned = options
            .include_any
            .as_ref()
            .map(|_| Self::parse_word_set(&options.include_any));

        // Fast candidate pre-filtering: check cheap scalar/bitmask constraints BEFORE
        // touching heap-allocated `String` data or hashing strings.
        let mut seen_words: AHashSet<&str> = AHashSet::with_hasher(fast_random_state());
        let mut candidate_indices: Vec<u32> = Vec::new();

        for (idx, w) in self.dictionary.words.iter().enumerate() {
            if options.no_consonants && !w.has_vowels {
                continue;
            }
            if !options.exhaustive {
                let len = usize::from(w.counts.total);
                if len < options.min_word_length || len > options.max_word_length {
                    continue;
                }
            }
            if !target_counts.can_subtract(&w.counts) {
                continue;
            }
            if !exclude_set.is_empty() && exclude_set.contains(w.text.as_str()) {
                continue;
            }
            if !seen_words.insert(w.text.as_str()) {
                continue;
            }
            candidate_indices.push(idx as u32);
        }

        if options.frequent_first && !self.dictionary.frequency_map.is_empty() {
            candidate_indices.sort_by_key(|&idx| {
                let text = self.dictionary.words[idx as usize].text.as_str();
                self.dictionary
                    .frequency_map
                    .get(text)
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }

        if target_counts.total > 0 && candidate_indices.is_empty() {
            return Ok(Vec::new());
        }

        let pos_regex: Vec<Regex> = options
            .positive_regex
            .as_ref()
            .map(|v| {
                v.iter()
                    .map(|s| Regex::new(s))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        let neg_regex: Vec<Regex> = options
            .negative_regex
            .as_ref()
            .map(|v| {
                v.iter()
                    .map(|s| Regex::new(s))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();

        let solutions = fast_dashset();
        let solutions_count = AtomicUsize::new(0);
        let timed_out_flag = AtomicBool::new(false);

        let search_min_words = if options.exhaustive {
            forced_words.len().max(1)
        } else {
            options.min_words.max(forced_words.len()).max(1)
        };
        let search_max_words = if options.exhaustive {
            options.exhaustive_word_limit.unwrap_or_else(|| {
                forced_words
                    .len()
                    .saturating_add(usize::from(target_counts.total))
            })
        } else {
            options.max_words
        };

        if search_min_words > search_max_words {
            return Ok(Vec::new());
        }

        let ctx = SolveContext {
            options,
            solutions: &solutions,
            solutions_count: &solutions_count,
            timed_out_flag: &timed_out_flag,
            start_time,
            pos_regex: &pos_regex,
            neg_regex: &neg_regex,
            include_any_set: include_any_owned.as_ref(),
            exclude_set: &exclude_set,
        };

        if target_counts.total == 0 {
            if (search_min_words..=search_max_words).contains(&forced_words.len()) {
                let refs: Vec<&str> = forced_words.iter().map(String::as_str).collect();
                self.check_solution_strs(
                    &refs,
                    options,
                    &solutions,
                    &solutions_count,
                    &pos_regex,
                    &neg_regex,
                    include_any_owned.as_ref(),
                    &exclude_set,
                    false,
                );
            }
        } else if let Some(target_packed) = PackedCounts::try_from_counts(&target_counts) {
            self.solve_packed(
                target_packed,
                &forced_words,
                &candidate_indices,
                search_min_words,
                search_max_words,
                &ctx,
            );
        } else {
            self.solve_fallback(
                target_counts,
                &forced_words,
                &candidate_indices,
                search_min_words,
                search_max_words,
                &ctx,
            );
        }

        let mut final_results: Vec<Vec<String>> = solutions.into_iter().collect();
        self.sort_results(&mut final_results, options);
        Ok(final_results)
    }

    /// Primary solver path using SWAR `u128` (`PackedCounts`), flat-array anagram equivalence
    /// grouping (`KeyGroups`), and O(1) hash lookup for the final word slot.
    fn solve_packed(
        &self,
        target_packed: PackedCounts,
        forced_words: &[String],
        candidate_indices: &[u32],
        search_min_words: usize,
        search_max_words: usize,
        ctx: &SolveContext<'_>,
    ) {
        // Group candidate words by identical `PackedCounts` into contiguous flat slices.
        let mut group_lookup: AHashMap<PackedCounts, u32> =
            AHashMap::with_capacity_and_hasher(candidate_indices.len(), fast_random_state());
        let mut groups: Vec<FastGroup> = Vec::with_capacity(candidate_indices.len());
        let mut word_to_group: Vec<u32> = Vec::with_capacity(candidate_indices.len());

        for &w_idx in candidate_indices {
            let w = &self.dictionary.words[w_idx as usize];
            // Every candidate word satisfies `target_counts.can_subtract(&w.counts)`,
            // so `w.packed` is guaranteed to be `Some`.
            let packed = w.packed.unwrap();
            let g_idx = match group_lookup.get(&packed) {
                Some(&existing) => {
                    groups[existing as usize].word_len += 1;
                    existing
                }
                None => {
                    let new_idx = groups.len() as u32;
                    group_lookup.insert(packed, new_idx);
                    groups.push(FastGroup {
                        packed,
                        mask: w.counts.mask,
                        len: w.counts.total,
                        word_start: 0,
                        word_len: 1,
                    });
                    new_idx
                }
            };
            word_to_group.push(g_idx);
        }

        let mut group_words = vec![0u32; candidate_indices.len()];
        let mut write_cursors = Vec::with_capacity(groups.len());
        let mut offset = 0u32;
        for g in &mut groups {
            g.word_start = offset;
            write_cursors.push(offset);
            offset += g.word_len;
        }
        for (&w_idx, &g_idx) in candidate_indices.iter().zip(word_to_group.iter()) {
            let cursor = &mut write_cursors[g_idx as usize];
            group_words[*cursor as usize] = w_idx;
            *cursor += 1;
        }

        let num_groups = groups.len();
        if num_groups == 0 {
            return;
        }

        let mut impossible_from = vec![0u128; num_groups];
        let mut min_len_from = vec![0usize; num_groups];
        let mut max_len_from = vec![0usize; num_groups];
        let mut acc_mask = 0u32;
        let mut cur_min = usize::MAX;
        let mut cur_max = 0usize;
        for i in (0..num_groups).rev() {
            acc_mask |= groups[i].mask;
            let l = usize::from(groups[i].len);
            if l < cur_min {
                cur_min = l;
            }
            if l > cur_max {
                cur_max = l;
            }
            impossible_from[i] = PackedCounts::impossible_mask(acc_mask);
            min_len_from[i] = cur_min;
            max_len_from[i] = cur_max;
        }

        let processed_count = Arc::new(AtomicUsize::new(0));
        #[cfg(not(target_arch = "wasm32"))]
        let stop_signal = Arc::new(AtomicBool::new(false));

        #[cfg(not(target_arch = "wasm32"))]
        let monitor_thread = {
            let monitor_processed = Arc::clone(&processed_count);
            let monitor_stop = Arc::clone(&stop_signal);
            let depth_count = search_max_words - search_min_words + 1;
            let total_top_groups = num_groups.saturating_mul(depth_count);
            std::thread::spawn(move || {
                let start = Instant::now();
                let mut last_print = Instant::now();
                while !monitor_stop.load(Ordering::Acquire) {
                    std::thread::park_timeout(Duration::from_millis(500));
                    if monitor_stop.load(Ordering::Acquire) {
                        break;
                    }
                    let elapsed = start.elapsed();
                    if elapsed > Duration::from_secs(10)
                        && last_print.elapsed() > Duration::from_secs(5)
                    {
                        let processed = monitor_processed.load(Ordering::Relaxed);
                        let percent = if total_top_groups > 0 {
                            (processed as f64 / total_top_groups as f64) * 100.0
                        } else {
                            100.0
                        };
                        eprintln!("Progress: {:.1}% processed ({:?})", percent, elapsed);
                        last_print = Instant::now();
                    }
                }
            })
        };

        let forced_refs: Vec<&str> = forced_words.iter().map(String::as_str).collect();

        // Iterative depth ensures timed and capped searches finish every shorter
        // word-count tier before considering longer combinations.
        for target_word_count in search_min_words..=search_max_words {
            if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
            {
                break;
            }
            if target_word_count <= forced_words.len() {
                continue;
            }

            let needed = target_word_count - forced_words.len();

            // O(1) direct lookup when only 1 word is needed to complete the phrase!
            if needed == 1 {
                if let Some(&g_idx) = group_lookup.get(&target_packed) {
                    let mut word_path = forced_refs.clone();
                    let mut steps = 0u32;
                    let group = &groups[g_idx as usize];
                    self.expand_group_path_fast(
                        &[g_idx],
                        0,
                        0,
                        &groups,
                        &group_words,
                        &mut word_path,
                        ctx,
                        &mut steps,
                    );
                    let _ = group;
                }
                processed_count.fetch_add(num_groups, Ordering::Relaxed);
                continue;
            }

            let target_total = target_packed.total();
            if target_total < needed * min_len_from[0]
                || target_total > needed * max_len_from[0]
                || (target_packed.0 & impossible_from[0]) != 0
            {
                processed_count.fetch_add(num_groups, Ordering::Relaxed);
                continue;
            }

            #[cfg(not(target_arch = "wasm32"))]
            groups.par_iter().enumerate().for_each(|(i, first_group)| {
                if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                    || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                {
                    processed_count.fetch_add(1, Ordering::Relaxed);
                    return;
                }

                if let Some(rem) = target_packed.subtract(first_group.packed) {
                    let mut group_path = Vec::with_capacity(needed);
                    group_path.push(i as u32);
                    let mut word_path = Vec::with_capacity(target_word_count);
                    word_path.extend_from_slice(&forced_refs);
                    let mut steps = 0u32;

                    self.backtrack_packed(
                        &groups,
                        &group_words,
                        &group_lookup,
                        &impossible_from,
                        &min_len_from,
                        &max_len_from,
                        i,
                        rem,
                        needed - 1,
                        &mut group_path,
                        &mut word_path,
                        ctx,
                        &mut steps,
                    );
                }
                processed_count.fetch_add(1, Ordering::Relaxed);
            });

            #[cfg(target_arch = "wasm32")]
            {
                let mut group_path = Vec::with_capacity(needed);
                let mut word_path = Vec::with_capacity(target_word_count);
                word_path.extend_from_slice(&forced_refs);
                let mut steps = 0u32;

                for (i, first_group) in groups.iter().enumerate() {
                    if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                        || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                    {
                        break;
                    }

                    if target_total < needed * min_len_from[i]
                        || target_total > needed * max_len_from[i]
                        || (target_packed.0 & impossible_from[i]) != 0
                    {
                        break;
                    }

                    if let Some(rem) = target_packed.subtract(first_group.packed) {
                        group_path.clear();
                        group_path.push(i as u32);
                        word_path.truncate(forced_refs.len());

                        self.backtrack_packed(
                            &groups,
                            &group_words,
                            &group_lookup,
                            &impossible_from,
                            &min_len_from,
                            &max_len_from,
                            i,
                            rem,
                            needed - 1,
                            &mut group_path,
                            &mut word_path,
                            ctx,
                            &mut steps,
                        );
                    }
                    processed_count.fetch_add(1, Ordering::Relaxed);
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            stop_signal.store(true, Ordering::Release);
            monitor_thread.thread().unpark();
            let _ = monitor_thread.join();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn backtrack_packed<'a>(
        &'a self,
        groups: &[FastGroup],
        group_words: &[u32],
        group_lookup: &AHashMap<PackedCounts, u32>,
        impossible_from: &[u128],
        min_len_from: &[usize],
        max_len_from: &[usize],
        start_idx: usize,
        rem: PackedCounts,
        remaining_slots: usize,
        group_path: &mut Vec<u32>,
        word_path: &mut Vec<&'a str>,
        ctx: &SolveContext<'_>,
        steps: &mut u32,
    ) {
        if Self::reached_solution_limit(ctx.options, ctx.solutions_count) {
            return;
        }
        if Self::check_timeout_amortized(ctx.options, ctx.start_time, ctx.timed_out_flag, steps) {
            return;
        }

        // O(1) hash lookup for the final word slot instead of scanning `start_idx..groups.len()`!
        if remaining_slots == 1 {
            if let Some(&last_g) = group_lookup.get(&rem) {
                if (last_g as usize) >= start_idx {
                    group_path.push(last_g);
                    self.expand_group_path_fast(
                        group_path,
                        0,
                        0,
                        groups,
                        group_words,
                        word_path,
                        ctx,
                        steps,
                    );
                    group_path.pop();
                }
            }
            return;
        }

        if rem.is_empty() {
            return;
        }

        let rem_total = rem.total();
        if rem_total < remaining_slots * min_len_from[start_idx]
            || rem_total > remaining_slots * max_len_from[start_idx]
            || (rem.0 & impossible_from[start_idx]) != 0
        {
            return;
        }

        for i in start_idx..groups.len() {
            if rem_total < remaining_slots * min_len_from[i]
                || rem_total > remaining_slots * max_len_from[i]
                || (rem.0 & impossible_from[i]) != 0
            {
                break;
            }

            if let Some(next_rem) = rem.subtract(groups[i].packed) {
                group_path.push(i as u32);
                self.backtrack_packed(
                    groups,
                    group_words,
                    group_lookup,
                    impossible_from,
                    min_len_from,
                    max_len_from,
                    i,
                    next_rem,
                    remaining_slots - 1,
                    group_path,
                    word_path,
                    ctx,
                    steps,
                );
                group_path.pop();

                if Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                    || ctx.timed_out_flag.load(Ordering::Relaxed)
                {
                    return;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_group_path_fast<'a>(
        &'a self,
        group_path: &[u32],
        pos: usize,
        prev_offset: u32,
        groups: &[FastGroup],
        group_words: &[u32],
        word_path: &mut Vec<&'a str>,
        ctx: &SolveContext<'_>,
        steps: &mut u32,
    ) {
        if pos == group_path.len() {
            self.check_solution_strs(
                word_path,
                ctx.options,
                ctx.solutions,
                ctx.solutions_count,
                ctx.pos_regex,
                ctx.neg_regex,
                ctx.include_any_set,
                ctx.exclude_set,
                false,
            );
            return;
        }

        let g_idx = group_path[pos];
        let group = &groups[g_idx as usize];
        let start_offset = if pos > 0 && group_path[pos] == group_path[pos - 1] {
            prev_offset
        } else {
            0
        };

        for offset in start_offset..group.word_len {
            if Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                || Self::check_timeout_amortized(
                    ctx.options,
                    ctx.start_time,
                    ctx.timed_out_flag,
                    steps,
                )
            {
                return;
            }

            let dict_idx = group_words[(group.word_start + offset) as usize] as usize;
            let word_str = self.dictionary.words[dict_idx].text.as_str();
            word_path.push(word_str);
            self.expand_group_path_fast(
                group_path,
                pos + 1,
                offset,
                groups,
                group_words,
                word_path,
                ctx,
                steps,
            );
            word_path.pop();
        }
    }

    /// Fallback solver for very long phrases where some letter appears >15 times (common) or >7 times (rare).
    /// Still leverages flat-array anagram grouping and O(1) final-word lookup.
    fn solve_fallback(
        &self,
        target_counts: CharCounts,
        forced_words: &[String],
        candidate_indices: &[u32],
        search_min_words: usize,
        search_max_words: usize,
        ctx: &SolveContext<'_>,
    ) {
        let mut group_lookup: AHashMap<CharCounts, u32> =
            AHashMap::with_capacity_and_hasher(candidate_indices.len(), fast_random_state());
        let mut groups: Vec<FallbackGroup> = Vec::with_capacity(candidate_indices.len());
        let mut word_to_group: Vec<u32> = Vec::with_capacity(candidate_indices.len());

        for &w_idx in candidate_indices {
            let counts = self.dictionary.words[w_idx as usize].counts;
            let g_idx = match group_lookup.get(&counts) {
                Some(&existing) => {
                    groups[existing as usize].word_len += 1;
                    existing
                }
                None => {
                    let new_idx = groups.len() as u32;
                    group_lookup.insert(counts, new_idx);
                    groups.push(FallbackGroup {
                        counts,
                        word_start: 0,
                        word_len: 1,
                    });
                    new_idx
                }
            };
            word_to_group.push(g_idx);
        }

        let mut group_words = vec![0u32; candidate_indices.len()];
        let mut write_cursors = Vec::with_capacity(groups.len());
        let mut offset = 0u32;
        for g in &mut groups {
            g.word_start = offset;
            write_cursors.push(offset);
            offset += g.word_len;
        }
        for (&w_idx, &g_idx) in candidate_indices.iter().zip(word_to_group.iter()) {
            let cursor = &mut write_cursors[g_idx as usize];
            group_words[*cursor as usize] = w_idx;
            *cursor += 1;
        }

        let num_groups = groups.len();
        if num_groups == 0 {
            return;
        }

        let mut possible_mask_from = vec![0u32; num_groups];
        let mut min_len_from = vec![0usize; num_groups];
        let mut max_len_from = vec![0usize; num_groups];
        let mut acc_mask = 0u32;
        let mut cur_min = usize::MAX;
        let mut cur_max = 0usize;
        for i in (0..num_groups).rev() {
            acc_mask |= groups[i].counts.mask;
            let l = usize::from(groups[i].counts.total);
            if l < cur_min {
                cur_min = l;
            }
            if l > cur_max {
                cur_max = l;
            }
            possible_mask_from[i] = acc_mask;
            min_len_from[i] = cur_min;
            max_len_from[i] = cur_max;
        }

        let forced_refs: Vec<&str> = forced_words.iter().map(String::as_str).collect();

        for target_word_count in search_min_words..=search_max_words {
            if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
            {
                break;
            }
            if target_word_count <= forced_words.len() {
                continue;
            }

            let needed = target_word_count - forced_words.len();
            if needed == 1 {
                if let Some(&g_idx) = group_lookup.get(&target_counts) {
                    let mut word_path = forced_refs.clone();
                    let mut steps = 0u32;
                    self.expand_group_path_fallback(
                        &[g_idx],
                        0,
                        0,
                        &groups,
                        &group_words,
                        &mut word_path,
                        ctx,
                        &mut steps,
                    );
                }
                continue;
            }

            #[cfg(not(target_arch = "wasm32"))]
            groups.par_iter().enumerate().for_each(|(i, first_group)| {
                if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                    || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                {
                    return;
                }
                if let Some(rem) = target_counts.subtract(&first_group.counts) {
                    let mut group_path = vec![i as u32];
                    let mut word_path = forced_refs.clone();
                    let mut steps = 0u32;
                    self.backtrack_fallback(
                        &groups,
                        &group_words,
                        &group_lookup,
                        &possible_mask_from,
                        &min_len_from,
                        &max_len_from,
                        i,
                        rem,
                        needed - 1,
                        &mut group_path,
                        &mut word_path,
                        ctx,
                        &mut steps,
                    );
                }
            });

            #[cfg(target_arch = "wasm32")]
            {
                let mut group_path = Vec::with_capacity(needed);
                let mut word_path = forced_refs.clone();
                let mut steps = 0u32;
                for (i, first_group) in groups.iter().enumerate() {
                    if Self::check_timeout_now(ctx.options, ctx.start_time, ctx.timed_out_flag)
                        || Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                    {
                        break;
                    }
                    if let Some(rem) = target_counts.subtract(&first_group.counts) {
                        group_path.clear();
                        group_path.push(i as u32);
                        word_path.truncate(forced_refs.len());
                        self.backtrack_fallback(
                            &groups,
                            &group_words,
                            &group_lookup,
                            &possible_mask_from,
                            &min_len_from,
                            &max_len_from,
                            i,
                            rem,
                            needed - 1,
                            &mut group_path,
                            &mut word_path,
                            ctx,
                            &mut steps,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn backtrack_fallback<'a>(
        &'a self,
        groups: &[FallbackGroup],
        group_words: &[u32],
        group_lookup: &AHashMap<CharCounts, u32>,
        possible_mask_from: &[u32],
        min_len_from: &[usize],
        max_len_from: &[usize],
        start_idx: usize,
        rem: CharCounts,
        remaining_slots: usize,
        group_path: &mut Vec<u32>,
        word_path: &mut Vec<&'a str>,
        ctx: &SolveContext<'_>,
        steps: &mut u32,
    ) {
        if Self::reached_solution_limit(ctx.options, ctx.solutions_count)
            || Self::check_timeout_amortized(ctx.options, ctx.start_time, ctx.timed_out_flag, steps)
        {
            return;
        }

        if remaining_slots == 1 {
            if let Some(&last_g) = group_lookup.get(&rem) {
                if (last_g as usize) >= start_idx {
                    group_path.push(last_g);
                    self.expand_group_path_fallback(
                        group_path,
                        0,
                        0,
                        groups,
                        group_words,
                        word_path,
                        ctx,
                        steps,
                    );
                    group_path.pop();
                }
            }
            return;
        }

        if rem.total == 0 {
            return;
        }

        let rem_total = usize::from(rem.total);
        if rem_total < remaining_slots * min_len_from[start_idx]
            || rem_total > remaining_slots * max_len_from[start_idx]
            || (rem.mask & !possible_mask_from[start_idx]) != 0
        {
            return;
        }

        for i in start_idx..groups.len() {
            if rem_total < remaining_slots * min_len_from[i]
                || rem_total > remaining_slots * max_len_from[i]
                || (rem.mask & !possible_mask_from[i]) != 0
            {
                break;
            }
            if let Some(next_rem) = rem.subtract(&groups[i].counts) {
                group_path.push(i as u32);
                self.backtrack_fallback(
                    groups,
                    group_words,
                    group_lookup,
                    possible_mask_from,
                    min_len_from,
                    max_len_from,
                    i,
                    next_rem,
                    remaining_slots - 1,
                    group_path,
                    word_path,
                    ctx,
                    steps,
                );
                group_path.pop();

                if Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                    || ctx.timed_out_flag.load(Ordering::Relaxed)
                {
                    return;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_group_path_fallback<'a>(
        &'a self,
        group_path: &[u32],
        pos: usize,
        prev_offset: u32,
        groups: &[FallbackGroup],
        group_words: &[u32],
        word_path: &mut Vec<&'a str>,
        ctx: &SolveContext<'_>,
        steps: &mut u32,
    ) {
        if pos == group_path.len() {
            self.check_solution_strs(
                word_path,
                ctx.options,
                ctx.solutions,
                ctx.solutions_count,
                ctx.pos_regex,
                ctx.neg_regex,
                ctx.include_any_set,
                ctx.exclude_set,
                false,
            );
            return;
        }

        let g_idx = group_path[pos];
        let group = &groups[g_idx as usize];
        let start_offset = if pos > 0 && group_path[pos] == group_path[pos - 1] {
            prev_offset
        } else {
            0
        };

        for offset in start_offset..group.word_len {
            if Self::reached_solution_limit(ctx.options, ctx.solutions_count)
                || Self::check_timeout_amortized(
                    ctx.options,
                    ctx.start_time,
                    ctx.timed_out_flag,
                    steps,
                )
            {
                return;
            }
            let dict_idx = group_words[(group.word_start + offset) as usize] as usize;
            let word_str = self.dictionary.words[dict_idx].text.as_str();
            word_path.push(word_str);
            self.expand_group_path_fallback(
                group_path,
                pos + 1,
                offset,
                groups,
                group_words,
                word_path,
                ctx,
                steps,
            );
            word_path.pop();
        }
    }

    pub fn calculate_word_score(&self, word: &str, mode: ScoreMode, max_rank: usize) -> f64 {
        let fallback_rank = (max_rank as u64).max(10_000_000_000u64) as f64;
        let rank = self
            .dictionary
            .frequency_map
            .get(word)
            .map(|&r| r as f64)
            .unwrap_or(fallback_rank);
        let base_score = (10.0 - rank.log10()).max(0.0);
        match mode {
            ScoreMode::Average | ScoreMode::Word => base_score,
            ScoreMode::Adjusted => base_score + (word.len() as f64 - 3.0) * 0.75,
        }
    }

    pub fn calculate_phrase_score(&self, path: &[String], mode: ScoreMode, max_rank: usize) -> f64 {
        if path.is_empty() {
            return 0.0;
        }
        match mode {
            ScoreMode::Average => {
                let total: f64 = path
                    .iter()
                    .map(|w| self.calculate_word_score(w, ScoreMode::Average, max_rank))
                    .sum();
                total / (path.len() as f64)
            }
            ScoreMode::Word => path
                .iter()
                .map(|w| self.calculate_word_score(w, ScoreMode::Word, max_rank))
                .fold(10.0, f64::min),
            ScoreMode::Adjusted => {
                let total: f64 = path
                    .iter()
                    .map(|w| self.calculate_word_score(w, ScoreMode::Adjusted, max_rank))
                    .sum();
                (total / (path.len() as f64)) + (1.0 / path.len() as f64) * 2.0
            }
        }
    }

    pub fn calculate_total_score(&self, path: &[String], mode: ScoreMode, max_rank: usize) -> f64 {
        path.iter()
            .map(|w| self.calculate_word_score(w, mode, max_rank))
            .sum()
    }

    #[allow(clippy::too_many_arguments)]
    fn check_solution_strs(
        &self,
        path: &[&str],
        options: &SolverOptions,
        solutions: &DashSet<Vec<String>, RandomState>,
        solutions_count: &AtomicUsize,
        pos_regex: &[Regex],
        neg_regex: &[Regex],
        include_any_set: Option<&AHashSet<String>>,
        exclude_set: &AHashSet<String>,
        check_word_lengths_and_consonants: bool,
    ) {
        if options.exhaustive {
            if let Some(limit) = options.exhaustive_word_limit {
                if path.is_empty() || path.len() > limit {
                    return;
                }
            }
        } else {
            if path.len() < options.min_words || path.len() > options.max_words {
                return;
            }
            if check_word_lengths_and_consonants {
                for &w in path {
                    if w.len() < options.min_word_length || w.len() > options.max_word_length {
                        return;
                    }
                    if options.no_consonants
                        && !w
                            .bytes()
                            .any(|b| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y'))
                    {
                        return;
                    }
                }
            }
        }

        if let Some(inc_set) = include_any_set {
            if !path.iter().any(|&w| inc_set.contains(w)) {
                return;
            }
        }

        if !exclude_set.is_empty() && path.iter().any(|&w| exclude_set.contains(w)) {
            return;
        }

        let max_rank = self.dictionary.frequency_map.len() + 1;
        if options.use_scoring
            && !self.dictionary.frequency_map.is_empty()
            && (options.min_score.is_some() || options.max_score.is_some())
        {
            match options.score_mode {
                ScoreMode::Word => {
                    for &w in path {
                        let s = self.calculate_word_score(w, options.score_mode, max_rank);
                        if let Some(min) = options.min_score {
                            if s < min {
                                return;
                            }
                        }
                        if let Some(max) = options.max_score {
                            if s > max {
                                return;
                            }
                        }
                    }
                }
                _ => {
                    let sum: f64 = path
                        .iter()
                        .map(|&w| self.calculate_word_score(w, options.score_mode, max_rank))
                        .sum();
                    let avg = sum / (path.len() as f64);
                    if let Some(min) = options.min_score {
                        if avg < min {
                            return;
                        }
                    }
                    if let Some(max) = options.max_score {
                        if avg > max {
                            return;
                        }
                    }
                }
            }
        }

        if !pos_regex.is_empty() || !neg_regex.is_empty() {
            let joined = path.join(" ");
            for re in pos_regex {
                if !re.is_match(&joined) {
                    return;
                }
            }
            for re in neg_regex {
                if re.is_match(&joined) {
                    return;
                }
            }
        }

        let mut sol: Vec<String> = path.iter().map(|&s| s.to_owned()).collect();

        #[cfg(feature = "linguistic")]
        if options.linguistic_reorder && sol.len() > 1 {
            sol = self.linguistic_reorder(&sol);
        } else if options.use_scoring && !self.dictionary.frequency_map.is_empty() {
            sol.sort_by(|a, b| {
                let sa = self.calculate_word_score(a, options.score_mode, max_rank);
                let sb = self.calculate_word_score(b, options.score_mode, max_rank);
                sb.partial_cmp(&sa).unwrap_or(CmpOrdering::Equal)
            });
        } else {
            sol.sort();
        }

        #[cfg(not(feature = "linguistic"))]
        if options.use_scoring && !self.dictionary.frequency_map.is_empty() {
            sol.sort_by(|a, b| {
                let sa = self.calculate_word_score(a, options.score_mode, max_rank);
                let sb = self.calculate_word_score(b, options.score_mode, max_rank);
                sb.partial_cmp(&sa).unwrap_or(CmpOrdering::Equal)
            });
        } else {
            sol.sort();
        }

        if solutions.insert(sol) {
            solutions_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[cfg(feature = "linguistic")]
    fn linguistic_reorder(&self, words: &[String]) -> Vec<String> {
        let mut best_perm = words.to_vec();
        let mut best_score = -1.0;

        for perm in words.iter().permutations(words.len()) {
            let score = self.score_linguistic_sequence(&perm);
            if score > best_score {
                best_score = score;
                best_perm = perm.into_iter().cloned().collect();
            }
        }
        best_perm
    }

    #[cfg(feature = "linguistic")]
    fn score_linguistic_sequence(&self, words: &[&String]) -> f64 {
        let mut score = 0.0;
        for window in words.windows(2) {
            let w1 = window[0].as_str();
            let w2 = window[1].as_str();
            let t1 = self
                .word_meta
                .get(w1)
                .copied()
                .unwrap_or_else(|| Dictionary::compute_pos_tags(w1));
            let t2 = self
                .word_meta
                .get(w2)
                .copied()
                .unwrap_or_else(|| Dictionary::compute_pos_tags(w2));

            if (t1 & POS_ADJ != 0) && (t2 & POS_NOUN != 0) {
                score += 10.0;
            }
            if (t1 & POS_NOUN != 0) && (t2 & POS_VERB != 0) {
                score += 8.0;
            }
            if (t1 & POS_VERB != 0) && (t2 & POS_NOUN != 0) {
                score += 5.0;
            }
            if (t1 & POS_VERB != 0) && (t2 & POS_ADJ != 0) {
                score += 4.0;
            }
            if (t1 & POS_ADJ != 0) && (t2 & POS_ADJ != 0) {
                score += 3.0;
            }
            if (t1 & POS_NOUN != 0) && (t2 & POS_NOUN != 0) {
                score += 2.0;
            }
        }
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_dict(words: &str) -> Solver {
        let mut dict = Dictionary::new();
        dict.add_words(words, 1);
        Solver::new(dict)
    }

    #[test]
    fn test_frequency_scoring() {
        let mut dict = Dictionary::new();
        dict.add_words("apple\npeach\nbanana", 1);
        dict.set_frequencies("banana\napple\npeach");
        let solver = Solver::new(dict);

        let opt = SolverOptions {
            max_words: 3,
            use_scoring: true,
            ..Default::default()
        };
        let res = solver.solve("applebanana", opt).unwrap();
        // banana (higher score) should be first
        assert_eq!(res[0], vec!["banana".to_string(), "apple".to_string()]);
    }

    #[test]
    fn test_frequency_filters() {
        let mut dict = Dictionary::new();
        dict.add_words("common\nrare", 1);
        dict.set_frequencies("common");
        let solver = Solver::new(dict);

        let opt = SolverOptions {
            min_score: Some(9.0), // very common
            exhaustive: false,
            use_cache: false,
            use_scoring: true,
            score_mode: ScoreMode::Word,
            ..Default::default()
        };
        let res = solver.solve("rare", opt).unwrap();
        assert!(res.is_empty());
    }

    #[test]
    fn test_frequency_words_use_dictionary_normalization() {
        let mut dict = Dictionary::new();
        dict.set_frequencies("the\nP.\nU.S.\nnaïve");

        assert_eq!(dict.frequency_map.get("the"), Some(&1));
        assert_eq!(dict.frequency_map.get("p"), Some(&2));
        assert_eq!(dict.frequency_map.get("us"), Some(&3));
        assert_eq!(dict.frequency_map.get("nave"), Some(&4));
    }

    #[test]
    fn test_combined_wordlists_are_deduplicated() {
        let mut dict = Dictionary::new();
        dict.add_words("rust\nstar", 1);
        dict.add_words("RUST\narts", 1);

        assert_eq!(dict.words.len(), 3);
    }

    #[test]
    fn test_dictionary_word_membership_uses_normalization() {
        let mut dictionary = Dictionary::new();
        dictionary.add_words("Rust\nStar", 1);

        assert!(dictionary.contains_word("RUST!"));
        assert!(dictionary.contains_word(" star "));
        assert!(!dictionary.contains_word("trust"));
        assert!(!dictionary.contains_word("---"));
    }

    #[test]
    fn test_frequent_first_changes_capped_search_order() {
        let mut dict = Dictionary::new();
        dict.add_words("ax\nby\nab\nxy", 1);
        dict.set_frequencies("ab\nxy\nax\nby");
        let solver = Solver::new(dict);

        let solve_one = |frequent_first| {
            let options = SolverOptions {
                min_words: 2,
                max_words: 2,
                min_word_length: 2,
                max_solutions: 1,
                frequent_first,
                ..Default::default()
            };
            rayon::ThreadPoolBuilder::new()
                .num_threads(1)
                .build()
                .unwrap()
                .install(|| solver.solve("axby", options).unwrap())
        };

        assert_eq!(
            solve_one(false),
            vec![vec!["ax".to_string(), "by".to_string()]]
        );
        assert_eq!(
            solve_one(true),
            vec![vec!["ab".to_string(), "xy".to_string()]]
        );
    }

    #[test]
    fn test_capped_search_finishes_shorter_word_counts_first() {
        let solver = setup_dict("ab\ncd\nef\nabc\ndef");
        let options = SolverOptions {
            min_words: 1,
            max_words: 3,
            min_word_length: 2,
            max_solutions: 1,
            ..Default::default()
        };

        let results = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap()
            .install(|| solver.solve("abcdef", options).unwrap());

        assert_eq!(results, vec![vec!["abc".to_string(), "def".to_string()]]);
    }

    #[test]
    fn test_unlimited_search_bypasses_time_and_solution_limits() {
        let solver = setup_dict("abc\ndef");
        let options = SolverOptions {
            min_words: 2,
            max_words: 2,
            min_word_length: 2,
            max_solutions: 0,
            timeout_seconds: 0.0,
            unlimited_search: true,
            ..Default::default()
        };

        let results = solver.solve("abcdef", options).unwrap();

        assert_eq!(results, vec![vec!["abc".to_string(), "def".to_string()]]);
    }

    #[test]
    fn test_exhaustive_word_limit_bounds_the_complete_search() {
        let solver = setup_dict("ab\ncd\nef\nabc\ndef");
        let options = SolverOptions {
            min_word_length: 20,
            max_solutions: 1,
            exhaustive: true,
            exhaustive_word_limit: Some(2),
            ..Default::default()
        };

        let results = solver.solve("abcdef", options).unwrap();

        assert_eq!(results, vec![vec!["abc".to_string(), "def".to_string()]]);
    }

    #[test]
    fn test_cached_complete_search_respects_a_smaller_word_limit() {
        let solver = setup_dict("ab\ncd\nef\nabc\ndef");
        let complete_three = SolverOptions {
            exhaustive: true,
            exhaustive_word_limit: Some(3),
            use_cache: true,
            ..Default::default()
        };
        let complete_two = SolverOptions {
            exhaustive: true,
            exhaustive_word_limit: Some(2),
            use_cache: true,
            ..Default::default()
        };

        let three_word_results = solver.solve("abcdef", complete_three).unwrap();
        let two_word_results = solver.solve("abcdef", complete_two).unwrap();

        assert!(
            three_word_results
                .iter()
                .any(|solution| solution.len() == 3)
        );
        assert!(two_word_results.iter().all(|solution| solution.len() <= 2));
        assert_eq!(
            two_word_results,
            vec![vec!["abc".to_string(), "def".to_string()]]
        );
    }

    #[test]
    fn test_comprehensive_features() {
        let solver =
            setup_dict("binary\nbrains\nrainy\nruns\nany\nin\napple\npeach\nrust\nstar\nfast");

        let opt1 = SolverOptions {
            must_include: Some(vec!["rust".to_string()]),
            min_word_length: 4,
            max_word_length: 5,
            exhaustive: false,
            use_cache: false,
            no_consonants: false,
            ..Default::default()
        };
        let res1 = solver.solve("ruststar", opt1).unwrap();
        assert!(res1.contains(&vec!["rust".to_string(), "star".to_string()]));

        let opt3 = SolverOptions {
            positive_regex: Some(vec!["^r.*".to_string(), ".*r$".to_string()]),
            negative_regex: Some(vec!["star".to_string()]),
            exhaustive: false,
            use_cache: false,
            no_consonants: false,
            ..Default::default()
        };
        let res3 = solver.solve("ruststar", opt3).unwrap();
        assert!(res3.is_empty());
    }

    #[test]
    fn test_must_include_subtraction() {
        let mut dict = Dictionary::new();
        dict.add_words("pear\npea\nrap", 1);
        let solver = Solver::new(dict);

        let opt = SolverOptions {
            must_include: Some(vec!["apple".to_string()]),
            exhaustive: false,
            use_cache: false,
            no_consonants: false,
            ..Default::default()
        };
        let phrase = "applepear";
        let res = solver.solve(phrase, opt).unwrap();
        assert!(
            res.iter()
                .any(|sol| sol.contains(&"apple".to_string()) && sol.contains(&"pear".to_string()))
        );
    }

    #[test]
    fn test_anagram_groups_and_repeated_group_combinations() {
        let solver = setup_dict("spot\npost\nstop\ncat\nact");

        // 1-word lookup from multi-word equivalence group
        let one_word = solver
            .solve(
                "tops",
                SolverOptions {
                    min_words: 1,
                    max_words: 1,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(one_word.len(), 3);

        // 2-word combinations within the SAME equivalence group (combinations with replacement: 3 * 4 / 2 = 6)
        let repeated_group = solver
            .solve(
                "spotpost",
                SolverOptions {
                    min_words: 2,
                    max_words: 2,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(repeated_group.len(), 6);

        // 3-word combinations across multiple equivalence groups (6 pairs of opst * 2 of act = 12)
        let multi_group = solver
            .solve(
                "spotpostcat",
                SolverOptions {
                    min_words: 3,
                    max_words: 3,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(multi_group.len(), 12);
    }

    #[test]
    fn test_fallback_path_when_counts_exceed_packed_bounds() {
        // 16 'e's exceeds the 5-bit max count (15) of PackedCounts, exercising `solve_fallback`
        let solver = setup_dict("eeeeeeee\neeee");
        let res = solver
            .solve(
                &"e".repeat(16),
                SolverOptions {
                    min_words: 2,
                    max_words: 4,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(res.contains(&vec!["eeeeeeee".to_string(), "eeeeeeee".to_string()]));
        assert!(res.contains(&vec![
            "eeee".to_string(),
            "eeee".to_string(),
            "eeeeeeee".to_string()
        ]));
        assert!(res.contains(&vec![
            "eeee".to_string(),
            "eeee".to_string(),
            "eeee".to_string(),
            "eeee".to_string()
        ]));
    }
}
