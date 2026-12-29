use anagram_rs::{Dictionary, ScoreMode, Solver, SolverOptions};
use clap::{ArgGroup, Parser};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Fast Multi-word Anagram Solver",
    long_about = "A high-performance tool to find multi-word anagrams with advanced filtering, frequency-based scoring, and linguistic reordering."
)]
#[clap(group(
    ArgGroup::new("frequency_filters")
        .args(&["min_score", "max_score", "mode", "score", "frequent_first"])
        .requires("freq")
        .multiple(true)
))]
struct Args {
    /// The phrase to find anagrams for (e.g., "listen silent").
    #[arg(value_name = "PHRASE")]
    phrase: String,

    /// Path to the primary dictionary file. If omitted, searches /usr/share/dict/.
    #[arg(short = 'd', long = "dict", value_name = "FILE")]
    dict: Option<PathBuf>,

    /// Path to a word frequency list (one word per line, most frequent first).
    /// Required for frequency-based scoring and filtering.
    #[arg(short = 'f', long = "freq", value_name = "FILE")]
    freq: Option<PathBuf>,

    /// Use the provided frequency list (--freq) as the ONLY source for words.
    #[arg(short = 'F', long, requires = "freq")]
    freq_as_dict: bool,

    /// Use BOTH the frequency list and the standard dictionary as word sources.
    #[arg(short = 'D', long, requires = "freq")]
    freq_and_dict: bool,

    /// Minimum number of words in a solution.
    #[arg(
        short = 'w',
        long = "min-words",
        default_value_t = 1,
        value_name = "INT"
    )]
    min_words: usize,

    /// Maximum number of words allowed in a solution.
    #[arg(
        short = 'W',
        long = "max-words",
        default_value_t = 4,
        value_name = "INT"
    )]
    max_words: usize,

    /// Minimum length of any individual word in the anagram.
    #[arg(
        short = 'l',
        long = "min-length",
        default_value_t = 1,
        value_name = "INT"
    )]
    min_length: usize,

    /// Maximum length of any individual word in the anagram.
    #[arg(
        short = 'L',
        long = "max-length",
        default_value_t = 30,
        value_name = "INT"
    )]
    max_length: usize,

    /// One or more regex patterns that the final solution MUST match.
    #[arg(short = 'p', long = "pos-regexp", value_name = "REGEX")]
    pos_regexp: Option<Vec<String>>,

    /// One or more regex patterns that the final solution MUST NOT match.
    #[arg(short = 'n', long = "neg-regexp", value_name = "REGEX")]
    neg_regexp: Option<Vec<String>>,

    /// Force specific words to be included (their letters are pre-subtracted from the phrase).
    #[arg(short = 'i', long, action = clap::ArgAction::Append, num_args = 1.., value_name = "WORD")]
    include: Option<Vec<String>>,

    /// Add these words to the dictionary for this run, even if they aren't in the wordlist files.
    #[arg(short = 'X', long, action = clap::ArgAction::Append, num_args = 1.., value_name = "WORD")]
    extra_words: Option<Vec<String>>,

    /// Exclude specific words from being used in any solution.
    #[arg(short = 'e', long, num_args = 1.., value_name = "WORD")]
    exclude: Option<Vec<String>>,

    /// Limit the number of solutions found before stopping.
    #[arg(
        short = 's',
        long = "max-solutions",
        default_value_t = 100000,
        value_name = "INT"
    )]
    max_solutions: usize,

    /// Stop searching after this many seconds.
    #[arg(short = 't', long, default_value_t = 30.0, value_name = "FLOAT")]
    timeout: f64,

    /// Enable frequency-based scoring and sorting (Higher score = More common).
    #[arg(short = 'S', long)]
    score: bool,

    /// Search words in frequency-list order so capped or timed searches favor common words.
    #[arg(long)]
    frequent_first: bool,

    /// [REQUIRES --freq] Minimum allowed score (0.0 - 10.0) based on selected --mode.
    #[arg(long, value_name = "FLOAT")]
    min_score: Option<f64>,

    /// [REQUIRES --freq] Maximum allowed score (0.0 - 10.0) based on selected --mode.
    #[arg(long, value_name = "FLOAT")]
    max_score: Option<f64>,

    /// [REQUIRES --freq] Scoring mode: 'average' (default), 'word' (every word must match score range), or 'adjusted' (prefers longer common words).
    #[arg(short = 'm', long, default_value = "average", value_parser = ["average", "word", "adjusted"])]
    mode: String,

    /// [REQUIRES --freq] Shorthand for '--mode adjusted'.
    #[arg(short = 'A', long)]
    adjusted: bool,

    /// Reorder words in solutions to be more linguistically plausible (e.g., 'fast car' vs 'car fast').
    #[arg(short = 'G', long)]
    linguistic: bool,

    /// Disable result caching.
    #[arg(long)]
    no_cache: bool,

    /// Enable result caching (now enabled by default).
    #[arg(short = 'c', long)]
    cache: bool,

    /// Ignore word count/length filters during search to find the full solution space. Recommended with --cache.
    #[arg(short = 'x', long)]
    exhaustive: bool,

    /// Shorthand for --cache --exhaustive (and --freq-and-dict if --freq is provided).
    #[arg(short = 'C', long)]
    caching_run: bool,

    /// Skip words that consist entirely of consonants (no a,e,i,o,u,y).
    #[arg(short = 'y', long)]
    no_consonants: bool,

    /// Save all found solutions to the specified file instead of printing them.
    #[arg(short = 'O', long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Print an abbreviated summary view.
    #[arg(short = 'u', long)]
    summary: bool,

    /// Number of columns in summary view.
    #[arg(short = 'k', long, default_value_t = 4)]
    cols: usize,

    /// Number of top anagrams to show in EACH word-number category.
    #[arg(short = 'T', long, default_value_t = 100)]
    top: usize,

    /// Number of word-count sections to show in summary.
    #[arg(short = 'z', long, default_value_t = 10)]
    sections: usize,

    /// Use 256-color ANSI for coloring words in summary.
    #[arg(short = '2', long = "256")]
    color_256: bool,

    /// Use 24-bit TrueColor for coloring words in summary.
    #[arg(short = '4', long = "24")]
    color_24bit: bool,
}

fn find_dictionary() -> Option<PathBuf> {
    let common_paths = [
        "/usr/share/dict/words",
        "/usr/share/dict/american-english",
        "/usr/share/dict/british-english",
    ];
    for p in common_paths {
        let path = std::path::Path::new(p);
        if path.exists() {
            return Some(path.to_path_buf());
        }
    }
    None
}

// Map a word to a color based on its characters
fn get_word_color(word: &str, is_24bit: bool, is_256: bool) -> String {
    if !is_24bit && !is_256 {
        return word.to_string();
    }

    let sum: u32 = word.chars().map(|c| c as u32).sum();
    let hue = ((sum * 137) % 360) as f32;
    let s = 0.85;
    let l = 0.65;

    let (r, g, b) = hsl_to_rgb(hue, s, l);

    if is_24bit {
        format!("\x1b[38;2;{};{};{}m{}\x1b[0m", r, g, b, word)
    } else {
        let r_idx = (r as f32 / 255.0 * 5.0).round() as u8;
        let g_idx = (g as f32 / 255.0 * 5.0).round() as u8;
        let b_idx = (b as f32 / 255.0 * 5.0).round() as u8;
        let code = 16 + 36 * r_idx + 6 * g_idx + b_idx;
        format!("\x1b[38;5;{}m{}\x1b[0m", code, word)
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;

    let (rp, gp, bp) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    (
        ((rp + m) * 255.0) as u8,
        ((gp + m) * 255.0) as u8,
        ((bp + m) * 255.0) as u8,
    )
}

fn print_summary(
    results: &[Vec<String>],
    solver: &Solver,
    options: &SolverOptions,
    cols: usize,
    top_per_category: usize,
    max_sections: usize,
    is_24bit: bool,
    is_256: bool,
) {
    if results.is_empty() {
        eprintln!("No solutions to summarize.");
        return;
    }

    let mut grouped: BTreeMap<usize, Vec<&Vec<String>>> = BTreeMap::new();
    for sol in results {
        grouped.entry(sol.len()).or_default().push(sol);
    }

    let max_rank = solver.dictionary.frequency_map.len() + 1;
    let has_scoring = options.use_scoring && !solver.dictionary.frequency_map.is_empty();
    let score_width = if has_scoring { 10 } else { 0 };

    for (section_idx, (wc, sols)) in grouped.iter().enumerate() {
        if section_idx >= max_sections {
            break;
        }

        let display_sols = if sols.len() > top_per_category {
            &sols[..top_per_category]
        } else {
            &sols[..]
        };

        let mut max_entry_width = 0;
        for sol in display_sols {
            let text_len: usize = sol.iter().map(|w| w.len()).sum();
            let width = score_width + text_len + sol.len().saturating_sub(1);
            if width > max_entry_width {
                max_entry_width = width;
            }
        }
        let col_width = max_entry_width + 2;

        println!(
            "\n{:^width$}",
            format!("--- {} Word Anagrams ---", wc),
            width = cols * col_width
        );

        let rows = (display_sols.len() + cols - 1) / cols;
        for r in 0..rows {
            let mut line = String::new();
            for c in 0..cols {
                let idx = c * rows + r;
                if let Some(sol) = display_sols.get(idx) {
                    let mut sol_str = String::new();

                    if has_scoring {
                        let score = solver.calculate_total_score(sol, options.score_mode, max_rank);
                        let avg_score = score / (sol.len() as f64);
                        sol_str.push_str(&format!("\x1b[32m[ {:5.2} ]\x1b[0m ", avg_score));
                    }

                    for (i, word) in sol.iter().enumerate() {
                        let c_word = get_word_color(word, is_24bit, is_256);
                        sol_str.push_str(&c_word);
                        if i < sol.len() - 1 {
                            sol_str.push(' ');
                        }
                    }

                    let text_len: usize = sol.iter().map(|w| w.len()).sum();
                    let vis_len = score_width + text_len + sol.len().saturating_sub(1);
                    let padding = col_width.saturating_sub(vis_len);

                    line.push_str(&sol_str);
                    line.push_str(&" ".repeat(padding));
                }
            }
            println!("{}", line);
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let mut dict = Dictionary::new();

    let freq_and_dict = args.freq_and_dict || args.caching_run;
    let use_cache = !args.no_cache;
    let exhaustive = args.exhaustive || args.caching_run;

    // Load sources
    if let Some(ref path) = args.freq {
        if args.freq_as_dict || freq_and_dict {
            eprintln!("Loading frequency list: {:?}", path);
            let text = fs::read_to_string(path)?;
            dict.add_words(&text, args.min_length);
        }
    }

    if !args.freq_as_dict {
        let dict_path = match args.dict {
            Some(p) => p,
            None => match find_dictionary() {
                Some(p) => p,
                None => {
                    anyhow::bail!("No dictionary found. Please specify one using --dict.");
                }
            },
        };
        eprintln!("Loading dictionary: {:?}", dict_path);
        let text = fs::read_to_string(&dict_path)?;
        dict.add_words(&text, args.min_length);
    }

    // Ensure --include words are in the dictionary
    if let Some(ref inc) = args.include {
        for list in inc {
            for word in list.split_whitespace() {
                dict.add_words(word, 1);
            }
        }
    }

    // Ensure --extra-words are in the dictionary
    if let Some(ref extra) = args.extra_words {
        for list in extra {
            for word in list.split_whitespace() {
                dict.add_words(word, 1);
            }
        }
    }

    if let Some(ref path) = args.freq {
        eprintln!("Loading frequency map: {:?}", path);
        let freq_text = fs::read_to_string(path)?;
        dict.set_frequencies(&freq_text);
    }

    let solver = Solver::new(dict);
    let score_mode = if args.adjusted || args.mode == "adjusted" {
        ScoreMode::Adjusted
    } else if args.mode == "word" {
        ScoreMode::Word
    } else {
        ScoreMode::Average
    };

    let cache_dir = if use_cache {
        let home = std::env::var("HOME").ok().map(PathBuf::from);
        if let Some(mut path) = home {
            path.push(".cache");
            path.push("anagram-rs");
            if !path.exists() {
                let _ = std::fs::create_dir_all(&path);
            }
            Some(path)
        } else {
            None
        }
    } else {
        None
    };

    let flattened_include: Option<Vec<String>> = args.include.map(|v| {
        v.into_iter()
            .flat_map(|s| {
                s.split_whitespace()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    });

    let options = SolverOptions {
        min_words: args.min_words,
        max_words: args.max_words,
        min_word_length: args.min_length,
        max_word_length: args.max_length,
        positive_regex: args.pos_regexp,
        negative_regex: args.neg_regexp,
        must_include: flattened_include,
        include_any: None,
        must_exclude: args.exclude,
        max_solutions: args.max_solutions,
        timeout_seconds: args.timeout,
        min_score: args.min_score,
        max_score: args.max_score,
        score_mode,
        linguistic_reorder: args.linguistic,
        frequent_first: args.frequent_first,
        exhaustive,
        exhaustive_word_limit: None,
        unlimited_search: false,
        use_cache,
        no_consonants: args.no_consonants,
        cache_dir,
        use_scoring: args.score
            || args.min_score.is_some()
            || args.max_score.is_some()
            || args.adjusted
            || args.mode != "average",
    };

    if exhaustive {
        eprintln!("Running in EXHAUSTIVE mode (finding all possible anagrams)...");
    }

    let start = std::time::Instant::now();
    let results = solver.solve(&args.phrase, options.clone())?;
    let duration = start.elapsed();

    if let Some(ref out_path) = args.output {
        let mut f = fs::File::create(out_path)?;
        for sol in &results {
            let sol_vec: &Vec<String> = sol;
            writeln!(f, "{}", sol_vec.join(" "))?;
        }
        eprintln!("Saved {} solutions to {:?}", results.len(), out_path);
    } else if args.summary {
        print_summary(
            &results,
            &solver,
            &options,
            args.cols,
            args.top,
            args.sections,
            args.color_24bit,
            args.color_256,
        );
        eprintln!("\nFound {} solutions in {:.2?}", results.len(), duration);
    } else {
        for sol in &results {
            let sol_vec: &Vec<String> = sol;
            println!("{}", sol_vec.join(" "));
        }
        eprintln!("\nFound {} solutions in {:.2?}", results.len(), duration);
    }

    #[cfg(not(feature = "linguistic"))]
    if args.linguistic {
        eprintln!(
            "\nWarning: --linguistic was specified but the binary was built without the 'linguistic' feature. Reordering was not performed."
        );
    }

    Ok(())
}
