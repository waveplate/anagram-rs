pub mod char_counts;
pub mod solver;

#[cfg(feature = "wasm")]
pub mod wasm;

pub use crate::solver::{Dictionary, ScoreMode, Solver, SolverOptions};

#[cfg(feature = "python")]
use pyo3::prelude::*;
#[cfg(feature = "python")]
use pyo3::types::PyList;

#[cfg(feature = "python")]
#[pyclass]
pub struct AnagramSolver {
    pub solver: crate::solver::Solver,
}

#[cfg(feature = "python")]
#[pymethods]
impl AnagramSolver {
    #[new]
    #[pyo3(signature = (*, path=None, text=None))]
    pub fn new(path: Option<&str>, text: Option<&str>) -> PyResult<Self> {
        let mut dict = crate::solver::Dictionary::new();
        if let Some(p) = path {
            dict.add_words_from_file(p, 1)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("{}", e)))?;
        } else if let Some(t) = text {
            dict.add_words(t, 1);
        }
        Ok(Self {
            solver: crate::solver::Solver::new(dict),
        })
    }

    #[staticmethod]
    #[pyo3(signature = (*, path))]
    pub fn from_file(path: &str) -> PyResult<Self> {
        let mut dict = crate::solver::Dictionary::new();
        dict.add_words_from_file(path, 1)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("{}", e)))?;
        Ok(Self {
            solver: crate::solver::Solver::new(dict),
        })
    }

    #[staticmethod]
    #[pyo3(signature = (*, text))]
    pub fn from_text(text: &str) -> Self {
        let mut dict = crate::solver::Dictionary::new();
        dict.add_words(text, 1);
        Self {
            solver: crate::solver::Solver::new(dict),
        }
    }

    pub fn add_words(&mut self, text: &str) {
        self.solver.dictionary.add_words(text, 1);
    }

    pub fn set_freq(&mut self, frequencies: &str) {
        self.solver.dictionary.set_frequencies(frequencies);
    }

    pub fn word_count(&self) -> usize {
        self.solver.dictionary.words.len()
    }

    pub fn freq_count(&self) -> usize {
        self.solver.dictionary.frequency_map.len()
    }

    pub fn has_word(&self, word: &str) -> bool {
        self.solver.dictionary.contains_word(word)
    }

    pub fn clear(&mut self) {
        self.solver.dictionary.clear();
        self.solver.word_meta.clear();
    }

    #[pyo3(signature = (
        phrase,
        min_words=1,
        max_words=4,
        min_word_len=1,
        max_word_len=30,
        pos_reg=None,
        neg_reg=None,
        inc=None,
        exc=None,
        max_sols=100000,
        timeout=30.0,
        min_score=None,
        max_score=None,
        mode="average",
        linguistic=false,
        exhaustive=false,
        cache=false,
        no_consonants=false,
        score=false,
        frequent_first=false,
        inc_any=None,
        exhaustive_word_limit=None,
        unlimited=false
    ))]
    #[allow(clippy::too_many_arguments)]
    pub fn solve<'py>(
        &self,
        py: Python<'py>,
        phrase: &str,
        min_words: usize,
        max_words: usize,
        min_word_len: usize,
        max_word_len: usize,
        pos_reg: Option<Vec<String>>,
        neg_reg: Option<Vec<String>>,
        inc: Option<Vec<String>>,
        exc: Option<Vec<String>>,
        max_sols: usize,
        timeout: f64,
        min_score: Option<f64>,
        max_score: Option<f64>,
        mode: &str,
        linguistic: bool,
        exhaustive: bool,
        cache: bool,
        no_consonants: bool,
        score: bool,
        frequent_first: bool,
        inc_any: Option<Vec<String>>,
        exhaustive_word_limit: Option<usize>,
        unlimited: bool,
    ) -> PyResult<Bound<'py, PyList>> {
        let score_mode = match mode {
            "word" => crate::solver::ScoreMode::Word,
            "adjusted" => crate::solver::ScoreMode::Adjusted,
            _ => crate::solver::ScoreMode::Average,
        };

        let use_scoring = score || min_score.is_some() || max_score.is_some() || mode == "adjusted";

        let mut options = crate::solver::SolverOptions {
            min_words,
            max_words,
            min_word_length: min_word_len,
            max_word_length: max_word_len,
            positive_regex: pos_reg,
            negative_regex: neg_reg,
            must_include: inc,
            include_any: inc_any,
            must_exclude: exc,
            max_solutions: max_sols,
            timeout_seconds: timeout,
            min_score,
            max_score,
            score_mode,
            linguistic_reorder: linguistic,
            frequent_first,
            exhaustive,
            exhaustive_word_limit,
            unlimited_search: unlimited,
            use_cache: cache,
            no_consonants,
            cache_dir: None,
            use_scoring,
        };

        if options.use_cache {
            if let Ok(home) = std::env::var("HOME") {
                let mut path = std::path::PathBuf::from(home);
                path.push(".cache");
                path.push("anagram-rs");
                let _ = std::fs::create_dir_all(&path);
                options.cache_dir = Some(path);
            }
        }

        let results = py
            .detach(|| self.solver.solve(phrase, options))
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("{}", e)))?;

        if use_scoring {
            let py_results = PyList::empty(py);
            let max_rank = self.solver.dictionary.frequency_map.len() + 1;
            for sol in results {
                let score = self
                    .solver
                    .calculate_phrase_score(&sol, score_mode, max_rank);
                let dict = pyo3::types::PyDict::new(py);
                dict.set_item("text", sol.join(" "))?;
                dict.set_item("score", score)?;
                dict.set_item("words", sol)?;
                py_results.append(dict)?;
            }
            Ok(py_results)
        } else {
            let py_results = PyList::empty(py);
            for sol in results {
                py_results.append(sol)?;
            }
            Ok(py_results)
        }
    }
}

#[cfg(feature = "python")]
#[pymodule]
fn anagram_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AnagramSolver>()?;
    Ok(())
}
