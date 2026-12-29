use crate::solver::{Dictionary, ScoreMode, Solver, SolverOptions};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct WasmSolverOptions {
    pub min_words: Option<usize>,
    pub max_words: Option<usize>,
    pub min_word_len: Option<usize>,
    pub max_word_len: Option<usize>,
    pub pos_reg: Option<Vec<String>>,
    pub neg_reg: Option<Vec<String>>,
    pub inc: Option<Vec<String>>,
    pub inc_any: Option<Vec<String>>,
    pub exc: Option<Vec<String>>,
    pub max_sols: Option<usize>,
    pub timeout: Option<f64>,
    pub min_score: Option<f64>,
    pub max_score: Option<f64>,
    pub mode: Option<String>,
    pub linguistic: Option<bool>,
    pub frequent_first: Option<bool>,
    pub exhaustive: Option<bool>,
    pub exhaustive_word_limit: Option<usize>,
    pub unlimited: Option<bool>,
    pub no_consonants: Option<bool>,
    pub score: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AnagramResult {
    pub text: String,
    pub words: Vec<String>,
    pub score: Option<f64>,
    pub word_scores: Vec<f64>,
}

#[wasm_bindgen]
pub struct AnagramSolver {
    solver: Solver,
}

#[wasm_bindgen]
impl AnagramSolver {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            solver: Solver::new(Dictionary::new()),
        }
    }

    #[wasm_bindgen(js_name = fromText)]
    pub fn from_text(text: &str, min_length: Option<usize>) -> Self {
        let mut dict = Dictionary::new();
        dict.add_words(text, min_length.unwrap_or(1));
        Self {
            solver: Solver::new(dict),
        }
    }

    #[wasm_bindgen]
    pub fn add_words(&mut self, text: &str, min_length: Option<usize>) {
        self.solver
            .dictionary
            .add_words(text, min_length.unwrap_or(1));
    }

    #[wasm_bindgen]
    pub fn set_frequencies(&mut self, frequencies: &str) {
        self.solver.dictionary.set_frequencies(frequencies);
    }

    #[wasm_bindgen]
    pub fn word_count(&self) -> usize {
        self.solver.dictionary.words.len()
    }

    #[wasm_bindgen]
    pub fn freq_count(&self) -> usize {
        self.solver.dictionary.frequency_map.len()
    }

    #[wasm_bindgen]
    pub fn has_word(&self, word: &str) -> bool {
        self.solver.dictionary.contains_word(word)
    }

    #[wasm_bindgen]
    pub fn clear(&mut self) {
        self.solver.dictionary.clear();
        self.solver.word_meta.clear();
    }

    #[wasm_bindgen]
    pub fn solve(&self, phrase: &str, options: JsValue) -> Result<JsValue, JsValue> {
        let opts: WasmSolverOptions = if options.is_undefined() || options.is_null() {
            WasmSolverOptions::default()
        } else {
            serde_wasm_bindgen::from_value(options)
                .map_err(|e| JsValue::from_str(&format!("Invalid options: {}", e)))?
        };

        let mode_str = opts.mode.as_deref().unwrap_or("average");
        let score_mode = match mode_str {
            "word" => ScoreMode::Word,
            "adjusted" => ScoreMode::Adjusted,
            _ => ScoreMode::Average,
        };

        let use_scoring = opts.score.unwrap_or(false)
            || opts.min_score.is_some()
            || opts.max_score.is_some()
            || mode_str == "adjusted";

        let rust_options = SolverOptions {
            min_words: opts.min_words.unwrap_or(1),
            max_words: opts.max_words.unwrap_or(3),
            min_word_length: opts.min_word_len.unwrap_or(1),
            max_word_length: opts.max_word_len.unwrap_or(32),
            positive_regex: opts.pos_reg,
            negative_regex: opts.neg_reg,
            must_include: opts.inc,
            include_any: opts.inc_any,
            must_exclude: opts.exc,
            max_solutions: opts.max_sols.unwrap_or(1_000_000),
            timeout_seconds: opts.timeout.unwrap_or(30.0),
            min_score: opts.min_score,
            max_score: opts.max_score,
            score_mode,
            linguistic_reorder: opts.linguistic.unwrap_or(false),
            frequent_first: opts.frequent_first.unwrap_or(false),
            exhaustive: opts.exhaustive.unwrap_or(false),
            exhaustive_word_limit: opts.exhaustive_word_limit,
            unlimited_search: opts.unlimited.unwrap_or(false),
            use_cache: false,
            no_consonants: opts.no_consonants.unwrap_or(true),
            cache_dir: None,
            use_scoring,
        };

        let raw_results = self
            .solver
            .solve(phrase, rust_options)
            .map_err(|e| JsValue::from_str(&format!("Solve error: {}", e)))?;

        let max_rank = self.solver.dictionary.frequency_map.len() + 1;
        let mut results = Vec::with_capacity(raw_results.len());

        for sol in raw_results {
            let (phrase_score, word_scores) =
                if use_scoring && !self.solver.dictionary.frequency_map.is_empty() {
                    let p_score = self
                        .solver
                        .calculate_phrase_score(&sol, score_mode, max_rank);
                    let scores = sol
                        .iter()
                        .map(|w| self.solver.calculate_word_score(w, score_mode, max_rank))
                        .collect();
                    (Some(p_score), scores)
                } else {
                    (None, Vec::new())
                };
            let text = sol.join(" ");

            results.push(AnagramResult {
                text,
                words: sol,
                score: phrase_score,
                word_scores,
            });
        }

        serde_wasm_bindgen::to_value(&results)
            .map_err(|e| JsValue::from_str(&format!("Serialization error: {}", e)))
    }
}
