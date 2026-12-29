# anagram-rs

A high-performance multi-word anagram solver implemented in Rust with Python bindings.

## Features

- **Blazing Fast**: Uses SIMD-friendly character count checks, bitmask pruning, and parallel search via `rayon`.
- **Flexible Filters**:
  - `min_words` / `max_words`: Control the number of words in a solution.
  - `min_word_length` / `max_word_length`: Control the length of individual words.
  - `must_include` (`-i`): Force specific words to be part of the solution (letters are pre-subtracted from the phrase).
  - `must_exclude` (`-e`): Prevent specific words from being used.
  - `positive_regex` (`-p`): List of regexes that *all* must match the final solution.
  - `negative_regex` (`-n`): List of regexes that *none* must match the final solution.
  - `--no-consonants` (`-y`): Skip words consisting entirely of consonants.
- **Word Frequency Scoring**: Order results by linguistic commonality using frequency lists.
- **Frequency-First Search**: Optionally traverse common words first so capped or timed searches find stronger candidates earlier.
- **Linguistic Plausibility (Optional)**: Automatically reorder words within an anagram to form plausible English phrases (e.g., "fast car" instead of "car fast").
- **Result Caching**: Persistent disk-based caching (`~/.cache/anagram-rs/`) for instant subsequent filtering. Enabled by default; use `--no-cache` to disable.
- **Python Bindings**: Easy to use from Python via `maturin`.
- **Standalone CLI**: Feature-rich CLI utility (`anagram`) with a visual summary mode.

## Installation & Building

### 1. Python

Download a wheel matching your operating system and CPU from [GitHub Releases](https://github.com/waveplate/anagram-rs/releases/latest). The wheels use Python's stable ABI and support standard CPython 3.8 and later.

```bash
python -m pip install path/to/downloaded.whl
```

Linux releases include glibc (manylinux) and musl (Alpine) wheels for x86-64 and ARM64. Releases also include wheels for Intel and Apple Silicon Macs and for x64, x86, and ARM64 Windows. If your platform has no matching wheel, try the source distribution with a recent Rust toolchain and a platform linker installed.

To build and install the extension from a checkout:

```bash
python -m pip install .
```

### 2. Rust CLI (Standard)

To build the standard CLI utility:

```bash
cargo build --release --bin anagram --no-default-features --features linguistic
# Binary at target/release/anagram
```

### 3. Static Binary (musl)

To build a fully static, dependency-free binary for Linux:

```bash
# 1. Install the musl target if not already present
rustup target add x86_64-unknown-linux-musl

# 2. Build with musl
cargo build --release --target x86_64-unknown-linux-musl --bin anagram --no-default-features --features linguistic
# Binary at target/x86_64-unknown-linux-musl/release/anagram
```

### 4. WebAssembly (WASM) & Web UI

To compile the WASM module and launch the Web UI:

```bash
# 1. Build WASM package and prepare dictionary assets
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.127 --locked
./build_wasm.sh

# 2. Serve the web directory with any static HTTP server
python3 -m http.server 8080 --directory web
```

Then open `http://localhost:8080` in your browser.

Deploy the rebuilt web UI over SSH with `./deploy_web.sh user@example.net:/path/to/site/`. Add `--dry-run --skip-build` to preview the upload using the existing build.

The web UI can combine any checked wordlists while keeping the frequency list
as a separate scoring source. Optional controls can add that frequency source
to the searchable vocabulary or remove both runtime and result-count limits
without ignoring the word-count and word-length controls.

The **Word Explorer** opens beside the anagram results, sorts unique words by
longest first and then descending result frequency, and builds exact match-all
filters without hiding the results. Searches are cached in the worker using the
phrase, every solver option, source-file content hashes, and dynamic words as
the cache key.

In the web UI, completed **Exclude** words are checked against the active
combined wordlist and then applied as a local result filter, without restarting
the solver. Use a space, comma, Enter, or blur to commit a word. Regex filters
are available in the collapsed **Advanced** section, with one pattern per line.

The bundled web dictionaries and frequency lists come from
[david47k/top-english-wordlists](https://github.com/david47k/top-english-wordlists). Use **Add Wordlist** or **Custom Frequency File** to load other files. See the [wordlist attribution](web/dict/top-english-wordlists-ATTRIBUTION.md) for licensing.

## Usage

### Command Line

The CLI utility `anagram` allows for powerful filtering and sorting. **All informational messages are printed to stderr, ensuring stdout contains only anagram results.**

```bash
# Basic usage (auto-detects dictionary in /usr/share/dict)
./anagram "listen silent"

# Visual summary with TrueColor word coloring
./anagram "listen silent" --summary --24 --freq freq.txt --score

# Use a caching run to pre-compute the full solution space
./anagram "listen silent" --freq freq.txt --caching-run

# Prioritize common words when a timeout or solution cap may stop the search early
./anagram "listen silent" --freq freq.txt --frequent-first

# Force-include specific words (even if not in wordlist)
./anagram "listen silent" --include listen
```

### Python

```python
from anagram_rs import AnagramSolver

solver = AnagramSolver.from_text(text="apple\npeach\nbanana\nrust\nstar")

results = solver.solve(
    "ruststar",
    min_word_len=2,
    inc=["rust"],
    linguistic=True,
    cache=True
)
# Reorders results like ['rust', 'star']
```

## Performance

- **Packed Character Counts**: Uses packed integer counts for fast subtraction and comparison, with an array fallback for longer inputs.
- **Bitmask Pruning**: Each state checks if remaining letters can even be satisfied by the remaining dictionary words using pre-calculated bitmasks.
- **Parallel Search**: The first level of the search tree is parallelized using all available CPU cores.
- **Progress Monitoring**: For long-running searches (>10s), progress updates are printed to stderr.
- **Caching**: Solutions are cached on disk based on the phrase, dictionary hash, and required words.
- **Linguistic Caching**: Part-of-speech (POS) tags are identified once during dictionary loading using rule-based analysis and cached in the `Word` struct.

## License

The source code is available under either the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE).
