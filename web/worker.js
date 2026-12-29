// Web Worker for anagram-rs WASM solver
import init, { AnagramSolver } from './pkg/anagram_rs.js?v=20261104.1';

let solver = null;
let isReady = false;
let sourceLoadGeneration = 0;
let currentSourceSignature = '';
let currentWordlistTexts = [];
let currentFrequencyText = '';
let currentIncludesFrequencyWords = false;
let currentDynamicSignature = '[]';
const dynamicWords = new Set();

const textCache = new Map();
const solveCache = new Map();
let cachedResultCount = 0;
const maxCacheEntries = 8;
const maxCachedResults = 500_000;
const maxResultsPerEntry = 200_000;

const wordlists = {
    topEnglish100k: 'dict/top_english_words_100k.txt',
    topEnglish1m: 'dict/top_english_words_1m.txt',
    topEnglishNouns500k: 'dict/top_english_nouns_500k.txt',
    topEnglishVerbs100k: 'dict/top_english_verbs_100k.txt',
    topEnglishAdjs100k: 'dict/top_english_adjs_100k.txt',
    topEnglishAdvs10k: 'dict/top_english_advs_10k.txt',
    topEnglishProns10k: 'dict/top_english_prons_10k.txt',
    topEnglishNums500: 'dict/top_english_nums_500.txt',
    topEnglishConjs500: 'dict/top_english_conjs_500.txt',
    topEnglishDets500: 'dict/top_english_dets_500.txt',
    topEnglishPrts500: 'dict/top_english_prts_500.txt',
    topEnglishAdps500: 'dict/top_english_adps_500.txt'
};

const frequencyLists = {
    topEnglish100k: wordlists.topEnglish100k,
    topEnglish1m: 'dict/top_english_words_1m.txt',
    topEnglishNouns500k: 'dict/top_english_nouns_500k.txt',
    topEnglishVerbs100k: 'dict/top_english_verbs_100k.txt',
    topEnglishAdjs100k: 'dict/top_english_adjs_100k.txt',
    topEnglishAdvs10k: 'dict/top_english_advs_10k.txt',
    topEnglishProns10k: 'dict/top_english_prons_10k.txt'
};

async function fetchText(url) {
    if (textCache.has(url)) return textCache.get(url);

    const response = await fetch(url);
    if (!response.ok) {
        throw new Error(`Failed to fetch ${url}: ${response.statusText}`);
    }
    const text = await response.text();
    textCache.set(url, text);
    return text;
}

function stableStringify(value) {
    if (Array.isArray(value)) {
        return `[${value.map(stableStringify).join(',')}]`;
    }
    if (value && typeof value === 'object') {
        const pairs = Object.keys(value)
            .sort()
            .map(key => `${JSON.stringify(key)}:${stableStringify(value[key])}`);
        return `{${pairs.join(',')}}`;
    }
    return JSON.stringify(value);
}

async function hashText(text) {
    const bytes = new TextEncoder().encode(text);
    const digest = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, '0')).join('');
}

function normalizeWord(word) {
    return word.toLowerCase().replace(/[^a-z]/g, '');
}

function addDynamicWords(words) {
    const additions = [];
    for (const rawWord of words || []) {
        const word = normalizeWord(rawWord);
        if (word && !dynamicWords.has(word)) {
            dynamicWords.add(word);
            additions.push(word);
        }
    }
    if (additions.length > 0) solver.add_words(additions.join('\n'), 1);
}

function rebuildCurrentSolver() {
    solver.clear();
    dynamicWords.clear();
    for (const text of currentWordlistTexts) solver.add_words(text, 1);
    solver.set_frequencies(currentFrequencyText);
    if (currentIncludesFrequencyWords) solver.add_words(currentFrequencyText, 1);
    currentDynamicSignature = '[]';
}

function getCachedSolve(key) {
    const entry = solveCache.get(key);
    if (!entry) return null;
    solveCache.delete(key);
    solveCache.set(key, entry);
    return entry;
}

function cacheSolve(key, results, elapsedMs) {
    if (results.length > maxResultsPerEntry) return;

    while (solveCache.size >= maxCacheEntries
        || (solveCache.size > 0 && cachedResultCount + results.length > maxCachedResults)) {
        const oldestKey = solveCache.keys().next().value;
        const oldest = solveCache.get(oldestKey);
        cachedResultCount -= oldest.results.length;
        solveCache.delete(oldestKey);
    }

    solveCache.set(key, { results, elapsedMs });
    cachedResultCount += results.length;
}

async function loadSources(sourceConfig, generation) {
    const config = sourceConfig || {};
    const wordlistNames = [...(config.wordlistNames || ['topEnglish100k'])].sort();
    const customWordlists = config.customWordlists || [];
    const frequencyName = config.frequencyName || 'topEnglish100k';

    self.postMessage({ type: 'STATUS', status: 'loading', message: 'Combining selected wordlists...' });
    const loadedWordlists = await Promise.all(wordlistNames.map(async name => {
        const url = wordlists[name];
        if (!url) throw new Error(`Unknown wordlist: ${name}`);
        return { id: name, text: await fetchText(url) };
    }));

    for (const source of customWordlists) {
        loadedWordlists.push({ id: `custom:${source.name}`, text: source.text || '' });
    }

    self.postMessage({ type: 'STATUS', status: 'loading', message: 'Loading frequency rankings...' });
    let frequencyText;
    let frequencyId;
    if (frequencyName === 'custom') {
        if (!config.customFrequency?.text) throw new Error('No custom frequency file was provided.');
        frequencyText = config.customFrequency.text;
        frequencyId = `custom:${config.customFrequency.name}`;
    } else {
        const frequencyUrl = frequencyLists[frequencyName];
        if (!frequencyUrl) throw new Error(`Unknown frequency list: ${frequencyName}`);
        frequencyText = await fetchText(frequencyUrl);
        frequencyId = frequencyName;
    }

    const wordlistHashes = await Promise.all(loadedWordlists.map(async source => ({
        id: source.id,
        sha256: await hashText(source.text)
    })));
    const sourceSignature = stableStringify({
        wordlists: wordlistHashes,
        frequency: { id: frequencyId, sha256: await hashText(frequencyText) },
        includeFrequencyWords: Boolean(config.includeFrequencyWords)
    });

    // Source loads can overlap when controls are changed quickly. Only the
    // newest requested configuration may replace the active solver state.
    if (generation !== sourceLoadGeneration) return false;

    currentWordlistTexts = loadedWordlists.map(source => source.text);
    currentFrequencyText = frequencyText;
    currentIncludesFrequencyWords = Boolean(config.includeFrequencyWords);
    currentSourceSignature = sourceSignature;
    rebuildCurrentSolver();

    isReady = true;
    self.postMessage({
        type: 'READY',
        wordCount: solver.word_count(),
        freqCount: solver.freq_count()
    });
    return true;
}

async function initialize(sourceConfig) {
    try {
        const generation = ++sourceLoadGeneration;
        self.postMessage({ type: 'STATUS', status: 'loading', message: 'Initializing WebAssembly engine...' });
        await init({
            module_or_path: new URL('./pkg/anagram_rs_bg.wasm?v=20261104.1', import.meta.url)
        });
        solver = new AnagramSolver();
        await loadSources(sourceConfig, generation);
    } catch (err) {
        isReady = false;
        self.postMessage({ type: 'ERROR', message: err.toString() });
    }
}

self.onmessage = async function (event) {
    const data = event.data;
    if (!data) return;

    switch (data.type) {
        case 'INIT':
            await initialize(data.sourceConfig);
            break;

        case 'LOAD_SOURCES':
            try {
                const generation = ++sourceLoadGeneration;
                isReady = false;
                await loadSources(data.sourceConfig, generation);
            } catch (err) {
                self.postMessage({ type: 'ERROR', message: err.toString() });
            }
            break;

        case 'CHECK_WORDS': {
            const words = Array.from(new Set((data.words || [])
                .map(normalizeWord)
                .filter(Boolean)));
            const presentWords = isReady && solver
                ? words.filter(word => solver.has_word(word))
                : [];
            self.postMessage({
                type: 'WORDS_CHECKED',
                requestId: data.requestId,
                ready: Boolean(isReady && solver),
                words,
                presentWords
            });
            break;
        }

        case 'SOLVE': {
            if (!isReady || !solver) {
                self.postMessage({ type: 'ERROR', message: 'Solver is not ready yet.' });
                return;
            }

            try {
                const dynamicForSearch = Array.from(new Set([
                    ...(data.extraWords || []),
                    ...(data.options?.inc || []),
                    ...(data.options?.inc_any || [])
                ].map(normalizeWord).filter(Boolean))).sort();
                const requestedDynamicSignature = stableStringify(dynamicForSearch);

                const cacheKey = stableStringify({
                    version: 1,
                    source: currentSourceSignature,
                    dynamicWords: dynamicForSearch,
                    phrase: normalizeWord(data.phrase || ''),
                    options: data.options || {}
                });
                const cached = getCachedSolve(cacheKey);
                if (cached) {
                    self.postMessage({
                        type: 'SOLVE_RESULTS',
                        phrase: data.phrase,
                        results: cached.results,
                        elapsedMs: cached.elapsedMs,
                        cached: true,
                        requestId: data.requestId
                    });
                    return;
                }

                if (requestedDynamicSignature !== currentDynamicSignature) {
                    rebuildCurrentSolver();
                    addDynamicWords(dynamicForSearch);
                    currentDynamicSignature = requestedDynamicSignature;
                }

                const startTime = performance.now();
                const results = solver.solve(data.phrase, data.options || {});
                const elapsedMs = performance.now() - startTime;
                cacheSolve(cacheKey, results, elapsedMs);

                self.postMessage({
                    type: 'SOLVE_RESULTS',
                    phrase: data.phrase,
                    results,
                    elapsedMs,
                    cached: false,
                    requestId: data.requestId
                });
            } catch (err) {
                self.postMessage({
                    type: 'SOLVE_ERROR',
                    phrase: data.phrase,
                    message: err.toString(),
                    requestId: data.requestId
                });
            }
            break;
        }
    }
};
