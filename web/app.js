// Main Web Application for anagram-rs

const state = {
    worker: null,
    isReady: false,
    allResults: [],
    filteredResults: [],
    allWordFacets: [],
    wordFacets: [],
    selectedAnagrams: new Set(),
    currentTab: 'all',
    currentPage: 1,
    pageSize: 60,
    currentPhrase: '',
    wordExplorerOpen: true,
    wordFilters: new Set(),
    filterPills: [],
    filterPillIdCounter: 0,
    excludeWords: [],
    excludePresentWords: new Set(),
    excludeCheckId: 0,
    excludeCheckContext: null,
    excludeDebounceTimer: null,
    pendingExcludeValidation: false,
    customWordlists: [],
    customFrequency: null,
    requestId: 0,
    solveDebounceTimer: null
};
const assetVersion = '20261104.1';

// DOM Elements
const el = {
    statusBadge: document.getElementById('status-badge'),
    statusDot: document.getElementById('status-dot'),
    statusText: document.getElementById('status-text'),
    lcdScreen: document.getElementById('lcd-screen'),
    dictCount: document.getElementById('dict-count'),
    freqCount: document.getElementById('freq-count'),
    resultsCount: document.getElementById('results-count'),
    resultsTime: document.getElementById('results-time'),
    lcdModeDisplay: document.getElementById('lcd-mode-display'),
    lcdSelectionDisplay: document.getElementById('lcd-selection-display'),
    phraseInput: document.getElementById('phrase-input'),
    btnClear: document.getElementById('btn-clear'),
    charTally: document.getElementById('char-tally'),
    btnSolve: document.getElementById('btn-solve'),
    resultsViewport: document.getElementById('results-viewport'),
    resultsGrid: document.getElementById('results-grid'),
    tabsContainer: document.getElementById('tabs-container'),
    resultsSearch: document.getElementById('results-search'),
    filterRegexMode: document.getElementById('filter-regex-mode'),
    filterPillsContainer: document.getElementById('filter-pills-container'),
    mixWordCounts: document.getElementById('mix-word-counts'),
    btnToggleWordExplorer: document.getElementById('btn-toggle-word-explorer'),
    btnCloseWordExplorer: document.getElementById('btn-close-word-explorer'),
    wordExplorerPanel: document.getElementById('word-explorer-panel'),
    wordExplorerList: document.getElementById('word-explorer-list'),
    uniqueWordsCount: document.getElementById('unique-words-count'),
    wordFilterSummary: document.getElementById('word-filter-summary'),
    btnClearWordFilters: document.getElementById('btn-clear-word-filters'),
    btnFirstPage: document.getElementById('btn-first-page'),
    btnJumpPrev10: document.getElementById('btn-jump-prev-10'),
    btnPrevPage: document.getElementById('btn-prev-page'),
    pageJumpInput: document.getElementById('page-jump-input'),
    totalPagesDisplay: document.getElementById('total-pages-display'),
    btnNextPage: document.getElementById('btn-next-page'),
    btnJumpNext10: document.getElementById('btn-jump-next-10'),
    btnLastPage: document.getElementById('btn-last-page'),
    btnCopySelected: document.getElementById('btn-copy-selected'),
    selectedCount: document.getElementById('selected-count'),
    btnClearSelection: document.getElementById('btn-clear-selection'),
    btnCopyAll: document.getElementById('btn-copy-all'),
    btnExportTxt: document.getElementById('btn-export-txt'),
    btnExportJson: document.getElementById('btn-export-json'),
    btnAbout: document.getElementById('btn-about'),
    statusHint: document.querySelector('.status-hint span'),
    wordlistCheckboxes: Array.from(document.querySelectorAll('.wordlist-checkbox')),
    btnWordlistsNone: document.getElementById('btn-wordlists-none'),
    btnWordlistsDefault: document.getElementById('btn-wordlists-default'),
    customWordlistUpload: document.getElementById('custom-wordlist-upload'),
    customWordlistList: document.getElementById('custom-wordlist-list'),
    frequencySelect: document.getElementById('frequency-select'),
    customFrequencyUpload: document.getElementById('custom-frequency-upload'),
    frequencyFileName: document.getElementById('frequency-file-name'),
    toast: document.getElementById('toast'),
    toastMsg: document.getElementById('toast-msg'),
    
    // Sliders & Value displays
    minWords: document.getElementById('min-words'),
    minWordsVal: document.getElementById('min-words-val'),
    maxWords: document.getElementById('max-words'),
    maxWordsVal: document.getElementById('max-words-val'),
    minWordLen: document.getElementById('min-word-len'),
    minWordLenVal: document.getElementById('min-word-len-val'),
    maxWordLen: document.getElementById('max-word-len'),
    maxWordLenVal: document.getElementById('max-word-len-val'),

    // Filter controls
    maxSolutions: document.getElementById('max-solutions'),
    timeoutSeconds: document.getElementById('timeout-seconds'),
    scoreMode: document.getElementById('score-mode'),
    includeAnyWords: document.getElementById('include-any-words'),
    includeHint: document.getElementById('include-hint'),
    includeWords: document.getElementById('include-words'),
    excludeWords: document.getElementById('exclude-words'),
    excludeHint: document.getElementById('exclude-hint'),
    extraWords: document.getElementById('extra-words'),
    positiveRegex: document.getElementById('positive-regex'),
    negativeRegex: document.getElementById('negative-regex'),
    noConsonants: document.getElementById('no-consonants'),
    useScoring: document.getElementById('use-scoring'),
    frequentFirst: document.getElementById('frequent-first'),
    linguisticReorder: document.getElementById('linguistic-reorder'),
    unlimitedSearch: document.getElementById('unlimited-search'),
    includeFrequencyWords: document.getElementById('include-frequency-words'),
};

// Show Toast
function showToast(message) {
    if (!el.toast) return;
    el.toastMsg.textContent = message;
    el.toast.classList.add('show');
    setTimeout(() => {
        el.toast.classList.remove('show');
    }, 1800);
}

// Calculate Character Tally
function updateCharTally(text) {
    el.charTally.innerHTML = '';
    const clean = text.toLowerCase().replace(/[^a-z]/g, '');
    if (!clean) return;

    const counts = {};
    for (const char of clean) {
        counts[char] = (counts[char] || 0) + 1;
    }

    const sortedChars = Object.keys(counts).sort();
    for (const char of sortedChars) {
        const chip = document.createElement('div');
        chip.className = 'char-chip';
        chip.innerHTML = `${char}<span class="count">${counts[char]}</span>`;
        el.charTally.appendChild(chip);
    }

    const totalChip = document.createElement('div');
    totalChip.className = 'char-chip';
    totalChip.style.borderColor = '#00ffff';
    totalChip.style.color = '#00ffff';
    totalChip.innerHTML = `LEN: <span class="count" style="color:#00ffff">${clean.length}</span>`;
    el.charTally.appendChild(totalChip);
}

// Validate Include Words against target phrase in real-time
function validateIncludeWords() {
    if (!el.includeHint) return;
    const phrase = el.phraseInput.value.toLowerCase().replace(/[^a-z]/g, '');
    const incList = parseWordList(el.includeWords.value);

    if (!incList || incList.length === 0) {
        el.includeHint.textContent = '';
        el.includeHint.className = 'input-hint';
        return;
    }

    const phraseCounts = {};
    for (const c of phrase) {
        phraseCounts[c] = (phraseCounts[c] || 0) + 1;
    }

    const incCounts = {};
    for (const w of incList) {
        for (const c of w) {
            incCounts[c] = (incCounts[c] || 0) + 1;
        }
    }

    const missing = [];
    for (const c of Object.keys(incCounts)) {
        const available = phraseCounts[c] || 0;
        if (incCounts[c] > available) {
            const diff = incCounts[c] - available;
            missing.push(`'${c}' ×${diff}`);
        }
    }

    if (missing.length > 0) {
        el.includeHint.textContent = `⚠️ Cannot fit: missing ${missing.join(', ')} in phrase`;
        el.includeHint.className = 'input-hint warn';
        return;
    }

    const totalPhraseChars = phrase.length;
    const totalIncChars = Object.values(incCounts).reduce((a, b) => a + b, 0);
    const remChars = totalPhraseChars - totalIncChars;

    const maxWords = parseInt(el.maxWords.value, 10) || 4;
    if (remChars > 0 && incList.length >= maxWords) {
        el.includeHint.textContent = `⚠️ ${incList.length} words fit, but ${remChars} letters remain (increase Max Words > ${maxWords})`;
        el.includeHint.className = 'input-hint warn';
    } else {
        el.includeHint.textContent = `✓ ${incList.length} words fit (${remChars} letters remaining)`;
        el.includeHint.className = 'input-hint ok';
    }
}

// Parse comma / space separated inputs
function parseWordList(str) {
    if (!str || !str.trim()) return null;
    const words = str
        .split(/[\s,]+/)
        .map(s => s.toLowerCase().replace(/[^a-z]/g, '').trim())
        .filter(Boolean);
    return words.length > 0 ? words : null;
}

// Regex patterns are one per line so spaces and commas remain available to regex syntax.
function parseRegexList(str) {
    if (!str || !str.trim()) return null;
    const patterns = str
        .split(/\r?\n/)
        .map(pattern => pattern.trim())
        .filter(Boolean);
    return patterns.length > 0 ? patterns : null;
}

function setExcludeHint(message = '', tone = '') {
    if (!el.excludeHint) return;
    el.excludeHint.textContent = message;
    el.excludeHint.className = `input-hint${tone ? ` ${tone}` : ''}`;
}

function queueExcludeValidation(forceTrailingWord = false) {
    clearTimeout(state.excludeDebounceTimer);
    if (forceTrailingWord) {
        validateExclusions(true);
        return;
    }

    state.excludeDebounceTimer = setTimeout(() => validateExclusions(false), 350);
}

function validateExclusions(forceTrailingWord = false) {
    const raw = el.excludeWords.value;
    const words = parseWordList(raw) || [];

    if (words.length === 0) {
        state.excludeWords = [];
        state.excludePresentWords.clear();
        state.pendingExcludeValidation = false;
        setExcludeHint();
        state.currentPage = 1;
        applyResultFilter();
        return;
    }

    const hasTrailingSeparator = /[\s,]$/.test(raw);
    const pendingWord = !forceTrailingWord && !hasTrailingSeparator ? words.at(-1) : null;
    const completedWords = pendingWord ? words.slice(0, -1) : words;

    // A word is only considered complete after a separator, Enter, or blur.
    // This avoids filtering on valid prefixes such as "ru" while someone is typing "rust".
    if (completedWords.length === 0) {
        state.excludeWords = [];
        state.excludePresentWords.clear();
        state.pendingExcludeValidation = false;
        setExcludeHint(`TYPE A SPACE, COMMA, OR PRESS ENTER TO APPLY: ${pendingWord.toUpperCase()}`, 'warn');
        state.currentPage = 1;
        applyResultFilter();
        return;
    }

    if (!state.isReady || !state.worker) {
        state.pendingExcludeValidation = true;
        setExcludeHint('WAITING FOR ACTIVE WORDLIST...', 'warn');
        return;
    }

    const requestId = ++state.excludeCheckId;
    state.excludeCheckContext = { requestId, raw, pendingWord };
    state.worker.postMessage({ type: 'CHECK_WORDS', requestId, words: completedWords });
}

function handleWordsChecked(data) {
    const context = state.excludeCheckContext;
    if (!context || data.requestId !== context.requestId || context.raw !== el.excludeWords.value) return;

    if (!data.ready || !state.isReady) {
        state.pendingExcludeValidation = true;
        return;
    }

    const presentWords = new Set(data.presentWords || []);
    const committedWords = data.words || [];

    state.excludeWords = committedWords;
    state.excludePresentWords = new Set(committedWords.filter(word => presentWords.has(word)));
    state.pendingExcludeValidation = false;

    const absentWords = committedWords.filter(word => !presentWords.has(word));
    if (absentWords.length > 0) {
        setExcludeHint(`NOT IN ACTIVE WORDLIST: ${absentWords.join(', ').toUpperCase()}`, 'warn');
    } else if (context.pendingWord) {
        setExcludeHint(`FILTERING CURRENT RESULTS: ${Array.from(state.excludePresentWords).join(', ').toUpperCase()} · WAITING: ${context.pendingWord.toUpperCase()}`, 'ok');
    } else {
        setExcludeHint(`FILTERING CURRENT RESULTS: ${Array.from(state.excludePresentWords).join(', ').toUpperCase()}`, 'ok');
    }

    state.currentPage = 1;
    applyResultFilter();
}

function getSourceConfig() {
    return {
        wordlistNames: el.wordlistCheckboxes
            .filter(checkbox => checkbox.checked)
            .map(checkbox => checkbox.value)
            .sort(),
        customWordlists: state.customWordlists
            .filter(source => source.enabled)
            .map(({ name, text }) => ({ name, text })),
        frequencyName: el.frequencySelect.value,
        customFrequency: state.customFrequency,
        includeFrequencyWords: el.includeFrequencyWords.checked,
    };
}

function updateUnlimitedControls() {
    const unlimited = el.unlimitedSearch.checked;
    el.maxSolutions.disabled = unlimited;
    el.timeoutSeconds.disabled = unlimited;
}

function reloadSources() {
    if (el.frequencySelect.value === 'custom' && !state.customFrequency) {
        state.isReady = false;
        el.btnSolve.disabled = true;
        el.statusDot.className = 'lcd-dot';
        el.statusText.textContent = 'SELECT FREQUENCY FILE';
        return;
    }

    const config = getSourceConfig();
    if (config.wordlistNames.length === 0
        && config.customWordlists.length === 0
        && !config.includeFrequencyWords) {
        state.isReady = false;
        el.btnSolve.disabled = true;
        el.statusDot.className = 'lcd-dot';
        el.statusText.textContent = 'SELECT A WORDLIST';
        return;
    }

    clearTimeout(state.solveDebounceTimer);
    state.pendingSolve = Boolean(el.phraseInput.value.trim());
    state.isReady = false;
    el.btnSolve.disabled = true;
    el.statusDot.className = 'lcd-dot';
    el.statusText.textContent = 'LOADING SOURCES...';

    if (state.isSolving && state.worker) {
        state.worker.terminate();
        state.worker = null;
        state.isSolving = false;
        initWorker(true);
    } else if (state.worker) {
        state.worker.postMessage({ type: 'LOAD_SOURCES', sourceConfig: config });
    } else {
        initWorker(true);
    }
}

function renderCustomWordlists() {
    el.customWordlistList.innerHTML = '';

    for (const source of state.customWordlists) {
        const row = document.createElement('label');
        row.className = 'source-option custom-source';

        const checkbox = document.createElement('input');
        checkbox.type = 'checkbox';
        checkbox.checked = source.enabled;
        checkbox.addEventListener('change', () => {
            source.enabled = checkbox.checked;
            reloadSources();
        });

        const name = document.createElement('span');
        name.className = 'source-name';
        name.textContent = source.name;
        name.title = source.name;

        const remove = document.createElement('button');
        remove.type = 'button';
        remove.className = 'remove-source';
        remove.textContent = 'REMOVE';
        remove.addEventListener('click', event => {
            event.preventDefault();
            state.customWordlists = state.customWordlists.filter(item => item.id !== source.id);
            renderCustomWordlists();
            reloadSources();
        });

        row.append(checkbox, name, remove);
        el.customWordlistList.appendChild(row);
    }
}

function showResultsMessage(message, tone = 'muted') {
    el.resultsGrid.className = 'results-grid status-grid';
    el.resultsGrid.removeAttribute('style');
    el.resultsGrid.innerHTML = '';

    const messageEl = document.createElement('div');
    messageEl.className = `empty-msg ${tone}`;
    messageEl.textContent = message;
    el.resultsGrid.appendChild(messageEl);
}

// Dynamic Viewport Page Size calculation so no scrollbar is ever needed
function calculateDynamicPageSize() {
    if (!el.resultsViewport) return 60;
    const rect = el.resultsViewport.getBoundingClientRect();
    const availableWidth = Math.max(100, rect.width - 16);
    const availableHeight = Math.max(100, rect.height - 16); // padding allowance

    const rowHeight = 30;
    const colWidth = 270;

    const numCols = Math.max(1, Math.floor(availableWidth / colWidth));
    const numRows = Math.max(1, Math.floor(availableHeight / rowHeight));

    // Configure the grid template dynamically to exact rows/cols
    if (el.resultsGrid) {
        el.resultsGrid.style.gridTemplateColumns = `repeat(${numCols}, minmax(0, 1fr))`;
        el.resultsGrid.style.gridTemplateRows = `repeat(${numRows}, ${rowHeight}px)`;
    }

    return numCols * numRows;
}

// Initialize Web Worker
function initWorker(autoSolve = false) {
    state.worker = new Worker(`worker.js?v=${assetVersion}`, { type: 'module' });

    state.worker.onmessage = function (e) {
        const data = e.data;
        if (!data) return;

        switch (data.type) {
            case 'STATUS':
                el.statusText.textContent = data.message.toUpperCase();
                el.statusDot.className = 'lcd-dot';
                break;

            case 'READY':
                state.isReady = true;
                state.isSolving = false;
                el.statusDot.className = 'lcd-dot ready';
                el.statusText.textContent = 'SYSTEM READY';
                el.btnSolve.disabled = false;
                if (data.wordCount !== undefined) {
                    el.dictCount.textContent = `${Math.round(data.wordCount / 1000)}k`;
                }
                if (data.freqCount !== undefined) {
                    el.freqCount.textContent = `${Math.round(data.freqCount / 1000)}k`;
                }

                if (state.pendingExcludeValidation || el.excludeWords.value.trim()) {
                    queueExcludeValidation(false);
                }
                
                if (autoSolve || state.pendingSolve || el.phraseInput.value.trim()) {
                    state.pendingSolve = false;
                    triggerSolve();
                }
                break;

            case 'SOLVE_RESULTS':
                handleSolveResults(data);
                break;

            case 'WORDS_CHECKED':
                handleWordsChecked(data);
                break;

            case 'SOLVE_ERROR':
            case 'ERROR':
                state.isSolving = false;
                if (el.lcdScreen) el.lcdScreen.classList.remove('searching');
                el.statusText.textContent = 'ERR';
                el.btnSolve.disabled = false;
                el.btnSolve.textContent = '▶ FIND ANAGRAMS';
                showResultsMessage(`[ ERROR: ${data.message} ]`, 'error');
                break;
        }
    };

    state.worker.postMessage({ type: 'INIT', sourceConfig: getSourceConfig() });
}

// Gather solver options from UI inputs
function getSolverOptions() {
    const minWords = parseInt(el.minWords.value, 10) || 1;
    const maxWords = parseInt(el.maxWords.value, 10) || 3;
    const minWordLen = parseInt(el.minWordLen.value, 10) || 1;
    const maxWordLen = parseInt(el.maxWordLen.value, 10) || 32;
    
    const inc = parseWordList(el.includeWords.value);
    const incAny = parseWordList(el.includeAnyWords.value);
    const posReg = parseRegexList(el.positiveRegex.value);
    const negReg = parseRegexList(el.negativeRegex.value);

    return {
        min_words: minWords,
        max_words: maxWords,
        min_word_len: minWordLen,
        max_word_len: maxWordLen,
        inc: inc,
        inc_any: incAny,
        // Exclusions are intentionally local result filters so typing one does not restart the solver.
        exc: null,
        pos_reg: posReg,
        neg_reg: negReg,
        min_score: null,
        max_score: null,
        mode: el.scoreMode.value,
        linguistic: el.linguisticReorder.checked,
        frequent_first: el.frequentFirst.checked,
        no_consonants: el.noConsonants.checked,
        exhaustive: false,
        exhaustive_word_limit: null,
        unlimited: el.unlimitedSearch.checked,
        score: el.useScoring.checked,
        max_sols: parseInt(el.maxSolutions.value, 10) || 1000000,
        timeout: parseFloat(el.timeoutSeconds.value) || 30.0,
    };
}

// Trigger solve operation (with instant cancellation of any in-flight search)
function triggerSolve() {
    const phrase = el.phraseInput.value.trim();
    if (!phrase) return;

    state.currentPhrase = phrase;
    state.requestId++;
    const thisRequestId = state.requestId;

    // If already solving, cancel in-flight computation immediately by terminating the worker
    if (state.isSolving && state.worker) {
        if (el.lcdScreen) el.lcdScreen.classList.remove('searching');
        state.worker.terminate();
        state.isReady = false;
        state.isSolving = false;
        initWorker(true);
        return;
    }

    if (!state.isReady) {
        state.pendingSolve = true;
        return;
    }

    state.isSolving = true;
    el.btnSolve.disabled = true;
    el.btnSolve.textContent = '⏳ SEARCHING...';
    if (el.lcdScreen) el.lcdScreen.classList.add('searching');

    // Update mode display
    const modeName = el.scoreMode.value.toUpperCase();
    el.lcdModeDisplay.textContent = `MODE: ${modeName}${el.useScoring.checked ? '' : ' (NOSCORE)'}`;

    // Only show searching placeholder if there are no existing results
    if (state.allResults.length === 0) {
        showResultsMessage(`[ SEARCHING ANAGRAMS FOR "${phrase.toUpperCase()}"... ]`, 'searching');
    }

    const options = getSolverOptions();
    const extraWords = parseWordList(el.extraWords.value) || [];

    state.worker.postMessage({
        type: 'SOLVE',
        phrase: phrase,
        options: options,
        extraWords: extraWords,
        requestId: thisRequestId
    });
}

function debouncedSolve() {
    clearTimeout(state.solveDebounceTimer);
    state.solveDebounceTimer = setTimeout(() => {
        if (el.phraseInput.value.trim()) {
            triggerSolve();
        }
    }, 100);
}

// Handle results from Web Worker
function handleSolveResults(data) {
    if (data.requestId !== state.requestId) {
        // Discard results from older canceled requests
        return;
    }

    state.isSolving = false;
    el.btnSolve.disabled = false;
    el.btnSolve.textContent = '▶ FIND ANAGRAMS';
    if (el.lcdScreen) el.lcdScreen.classList.remove('searching');

    state.allResults = data.results || [];
    state.currentPage = 1;
    state.currentTab = 'all';
    state.wordFilters.clear();
    state.allWordFacets = getWordFacets(state.allResults);
    state.wordFacets = state.allWordFacets;

    el.resultsTime.textContent = data.cached ? 'CACHED' : `${data.elapsedMs.toFixed(1)}ms`;
    el.resultsCount.textContent = state.allResults.length.toLocaleString();

    buildTabs();
    applyResultFilter();
}

// Build word count tabs
function buildTabs() {
    el.tabsContainer.innerHTML = '';
    el.tabsContainer.classList.toggle('hidden', el.mixWordCounts.checked);

    const counts = {};
    for (const sol of state.allResults) {
        const len = sol.words.length;
        counts[len] = (counts[len] || 0) + 1;
    }

    const allBtn = document.createElement('button');
    allBtn.className = `tab-btn ${state.currentTab === 'all' ? 'active' : ''}`;
    allBtn.textContent = `ALL (${state.allResults.length})`;
    allBtn.onclick = () => {
        state.currentTab = 'all';
        state.currentPage = 1;
        updateTabActive();
        applyResultFilter();
    };
    el.tabsContainer.appendChild(allBtn);

    const sortedLens = Object.keys(counts).map(Number).sort((a, b) => a - b);
    for (const len of sortedLens) {
        const btn = document.createElement('button');
        btn.className = `tab-btn ${state.currentTab === String(len) ? 'active' : ''}`;
        btn.textContent = `${len}W (${counts[len]})`;
        btn.dataset.len = len;
        btn.onclick = () => {
            state.currentTab = String(len);
            state.currentPage = 1;
            updateTabActive();
            applyResultFilter();
        };
        el.tabsContainer.appendChild(btn);
    }
}

function updateTabActive() {
    const tabs = el.tabsContainer.querySelectorAll('.tab-btn');
    tabs.forEach(tab => {
        if (state.currentTab === 'all' && tab.textContent.startsWith('ALL')) {
            tab.classList.add('active');
        } else if (tab.dataset.len === state.currentTab) {
            tab.classList.add('active');
        } else {
            tab.classList.remove('active');
        }
    });
}

function getWordFacets(results) {
    const counts = new Map();

    for (const solution of results) {
        for (const word of new Set(solution.words)) {
            counts.set(word, (counts.get(word) || 0) + 1);
        }
    }

    return Array.from(counts, ([word, count]) => ({ word, count }))
        .sort((a, b) => b.word.length - a.word.length
            || b.count - a.count
            || a.word.localeCompare(b.word));
}

function getActiveFilterDefinitions() {
    const filters = [];
    let colorIndex = 0;

    // 1. Selected Word Explorer words
    for (const word of state.wordFilters) {
        filters.push({
            type: 'word',
            key: word,
            label: word,
            colorIndex: colorIndex % 10,
            test: (sol) => sol.words.includes(word)
        });
        colorIndex++;
    }

    // 2. Active filter pills
    for (const pill of state.filterPills) {
        if (pill.enabled && pill.text.trim()) {
            const pattern = pill.text.trim();
            const isRegex = pill.isRegex;
            filters.push({
                type: 'pill',
                id: pill.id,
                key: `pill:${pill.id}`,
                label: pill.text,
                colorIndex: colorIndex % 10,
                test: (sol) => testFilterPattern(sol.text, sol.words, pattern, isRegex)
            });
            colorIndex++;
        }
    }

    return filters;
}

function updateWordExplorerUI(wordFacets) {
    el.uniqueWordsCount.textContent = wordFacets.length.toLocaleString();
    el.btnToggleWordExplorer.classList.toggle('active', state.wordExplorerOpen);
    el.btnToggleWordExplorer.setAttribute('aria-expanded', state.wordExplorerOpen ? 'true' : 'false');
    el.wordExplorerPanel.classList.toggle('open', state.wordExplorerOpen);
    el.wordExplorerPanel.setAttribute('aria-hidden', state.wordExplorerOpen ? 'false' : 'true');
    el.btnClearWordFilters.disabled = state.wordFilters.size === 0;

    if (state.wordFilters.size === 0) {
        el.wordFilterSummary.textContent = 'NO WORD FILTERS · MATCH ALL';
    } else {
        const words = Array.from(state.wordFilters).sort();
        el.wordFilterSummary.textContent = `MATCH ANY (OR): ${words.join(' | ')}`;
    }

    if (el.statusHint) {
        el.statusHint.textContent = state.wordExplorerOpen
            ? 'WORD FILTERS (OR) UPDATE THE ANAGRAM VIEW LIVE'
            : 'TIP: CLICK ANY ANAGRAM TO HIGHLIGHT & BATCH COPY';
    }
}

function toggleWordExplorer(forceOpen = null) {
    state.wordExplorerOpen = forceOpen ?? !state.wordExplorerOpen;
    state.currentPage = 1;
    updateWordExplorerUI(state.wordFacets);
    renderCurrentPage();
    renderWordExplorerPanel();
}

// Multi-word pattern matching (wildcard * / ? and regex)
function testFilterPattern(solText, wordsArray, pattern, isRegex) {
    if (!pattern) return true;
    if (isRegex) {
        try {
            const re = new RegExp(pattern, 'i');
            return re.test(solText);
        } catch (err) {
            return false;
        }
    }

    if (pattern.includes('*') || pattern.includes('?')) {
        const escaped = pattern
            .replace(/[.+^${}()|[\]\\]/g, '\\$&')
            .replace(/\*/g, '.*')
            .replace(/\?/g, '.');
        try {
            const wordRegex = new RegExp(`^${escaped}$`, 'i');
            const phraseRegex = new RegExp(escaped, 'i');
            return (wordsArray && wordsArray.some(w => wordRegex.test(w))) || phraseRegex.test(solText);
        } catch (err) {
            return solText.toLowerCase().includes(pattern.toLowerCase());
        }
    }

    return solText.toLowerCase().includes(pattern.toLowerCase());
}

function addFilterPill(text, isRegex) {
    const clean = text.trim();
    if (!clean) return;
    state.filterPills.push({
        id: ++state.filterPillIdCounter,
        text: clean,
        enabled: true,
        isRegex: Boolean(isRegex)
    });
    renderFilterPills();
    state.currentPage = 1;
    applyResultFilter();
}

function toggleFilterPill(id) {
    const pill = state.filterPills.find(p => p.id === id);
    if (pill) {
        pill.enabled = !pill.enabled;
        renderFilterPills();
        state.currentPage = 1;
        applyResultFilter();
    }
}

function deleteFilterPill(id) {
    state.filterPills = state.filterPills.filter(p => p.id !== id);
    renderFilterPills();
    state.currentPage = 1;
    applyResultFilter();
}

function renderFilterPills() {
    if (!el.filterPillsContainer) return;
    el.filterPillsContainer.innerHTML = '';
    const activeFilters = getActiveFilterDefinitions();

    for (const pill of state.filterPills) {
        const pillDef = activeFilters.find(f => f.type === 'pill' && f.id === pill.id);
        const colorClass = pillDef && pill.enabled ? `filter-color-${pillDef.colorIndex}` : '';

        const pillEl = document.createElement('div');
        pillEl.className = `filter-pill ${colorClass}${pill.isRegex ? ' regex-pill' : ''}${pill.enabled ? '' : ' disabled'}`.trim();
        pillEl.title = `${pill.isRegex ? '[REGEX] ' : ''}"${pill.text}" - Click to ${pill.enabled ? 'disable' : 'enable'}, ✕ to delete`;

        const textSpan = document.createElement('span');
        textSpan.className = 'filter-pill-text';
        textSpan.textContent = `${pill.isRegex ? '/' : ''}${pill.text}${pill.isRegex ? '/' : ''}`;
        pillEl.appendChild(textSpan);

        const delBtn = document.createElement('button');
        delBtn.type = 'button';
        delBtn.className = 'filter-pill-delete';
        delBtn.textContent = '✕';
        delBtn.title = 'Delete filter';
        delBtn.addEventListener('click', (e) => {
            e.stopPropagation();
            deleteFilterPill(pill.id);
        });
        pillEl.appendChild(delBtn);

        pillEl.addEventListener('click', () => {
            toggleFilterPill(pill.id);
        });

        el.filterPillsContainer.appendChild(pillEl);
    }
}

// Filter results by word count, text query, filter pills, and exact selected words (OR logic).
function applyResultFilter() {
    let filtered = state.allResults;

    if (!el.mixWordCounts.checked && state.currentTab !== 'all') {
        const targetLen = parseInt(state.currentTab, 10);
        filtered = filtered.filter(sol => sol.words.length === targetLen);
    }

    // Active OR filters (from Word Explorer words and Filter Pills)
    const activeFilters = getActiveFilterDefinitions();
    if (activeFilters.length > 0) {
        filtered = filtered.filter(sol => activeFilters.some(f => f.test(sol)));
    }

    // Live search query in filter box
    const query = el.resultsSearch.value.trim();
    if (query) {
        const isRegex = el.filterRegexMode ? el.filterRegexMode.checked : false;
        filtered = filtered.filter(sol => testFilterPattern(sol.text, sol.words, query, isRegex));
    }

    if (state.excludePresentWords.size > 0) {
        filtered = filtered.filter(solution => !solution.words
            .some(word => state.excludePresentWords.has(word)));
    }

    if (el.mixWordCounts.checked) {
        filtered = [...filtered].sort((a, b) => {
            const scoreA = Number.isFinite(a.score) ? a.score : Number.NEGATIVE_INFINITY;
            const scoreB = Number.isFinite(b.score) ? b.score : Number.NEGATIVE_INFINITY;
            return scoreB - scoreA || a.words.length - b.words.length || a.text.localeCompare(b.text);
        });
    }

    state.filteredResults = filtered;
    el.resultsCount.textContent = filtered.length === state.allResults.length
        ? state.allResults.length.toLocaleString()
        : `${filtered.length.toLocaleString()}/${state.allResults.length.toLocaleString()}`;
    
    // Note: Word explorer list retains the full candidate word list from the solve
    state.wordFacets = state.allWordFacets;
    updateWordExplorerUI(state.wordFacets);
    renderCurrentPage();
    renderWordExplorerPanel();
    renderFilterPills();
}

// Update selection display and buttons
function updateSelectionUI() {
    const count = state.selectedAnagrams.size;
    el.selectedCount.textContent = count;
    el.lcdSelectionDisplay.textContent = `[ ${count} SELECTED ]`;
    el.btnCopySelected.disabled = count === 0;
    el.btnClearSelection.disabled = count === 0;
}

function updatePaginationUI(totalPages) {
    const hasPages = totalPages > 0;
    const isFirst = state.currentPage <= 1;
    const isLast = state.currentPage >= totalPages;

    if (el.pageJumpInput) {
        el.pageJumpInput.value = hasPages ? state.currentPage : 0;
        el.pageJumpInput.max = Math.max(1, totalPages);
        el.pageJumpInput.disabled = !hasPages;
    }
    if (el.totalPagesDisplay) {
        el.totalPagesDisplay.textContent = totalPages.toLocaleString();
    }

    if (el.btnFirstPage) el.btnFirstPage.disabled = !hasPages || isFirst;
    if (el.btnJumpPrev10) el.btnJumpPrev10.disabled = !hasPages || isFirst;
    if (el.btnPrevPage) el.btnPrevPage.disabled = !hasPages || isFirst;

    if (el.btnNextPage) el.btnNextPage.disabled = !hasPages || isLast;
    if (el.btnJumpNext10) el.btnJumpNext10.disabled = !hasPages || isLast;
    if (el.btnLastPage) el.btnLastPage.disabled = !hasPages || isLast;
}

function goToPage(targetPage) {
    const totalPages = Math.ceil(state.filteredResults.length / state.pageSize) || 1;
    let page = parseInt(targetPage, 10);
    if (isNaN(page)) page = 1;
    if (page < 1) page = 1;
    if (page > totalPages) page = totalPages;

    if (page !== state.currentPage) {
        state.currentPage = page;
        renderCurrentPage();
    } else if (el.pageJumpInput) {
        el.pageJumpInput.value = state.currentPage;
    }
}

// Render the current page of results with exact viewport fit and color-coded matching cells
function renderCurrentPage() {
    el.resultsGrid.className = 'results-grid anagram-results-grid';
    el.resultsGrid.innerHTML = '';

    if (state.filteredResults.length === 0) {
        showResultsMessage('[ NO ANAGRAMS MATCH THE CURRENT FILTERS ]');
        updatePaginationUI(0);
        return;
    }

    state.pageSize = calculateDynamicPageSize();

    const totalPages = Math.ceil(state.filteredResults.length / state.pageSize);
    if (state.currentPage > totalPages) state.currentPage = totalPages;
    if (state.currentPage < 1) state.currentPage = 1;

    const startIdx = (state.currentPage - 1) * state.pageSize;
    const pageItems = state.filteredResults.slice(startIdx, startIdx + state.pageSize);
    const activeFilters = getActiveFilterDefinitions();

    for (const item of pageItems) {
        let matchColorClass = '';
        if (activeFilters.length > 0) {
            const matched = activeFilters.find(f => f.test(item));
            if (matched) {
                matchColorClass = `filter-color-${matched.colorIndex}`;
            }
        }

        const row = document.createElement('div');
        row.className = `compact-row ${matchColorClass} ${state.selectedAnagrams.has(item.text) ? 'selected' : ''}`.trim();

        // Click to toggle highlight/selection
        row.onclick = () => {
            if (state.selectedAnagrams.has(item.text)) {
                state.selectedAnagrams.delete(item.text);
                row.classList.remove('selected');
            } else {
                state.selectedAnagrams.add(item.text);
                row.classList.add('selected');
            }
            updateSelectionUI();
        };

        const textSpan = document.createElement('span');
        textSpan.className = 'compact-text';
        textSpan.textContent = item.text;
        textSpan.title = item.text;
        row.appendChild(textSpan);

        const rightDiv = document.createElement('div');
        rightDiv.className = 'compact-right';

        // Only display score badge if scoring was requested and score exists
        if (el.useScoring.checked && item.score !== null && item.score !== undefined) {
            const scoreBadge = document.createElement('span');
            scoreBadge.className = 'score-badge';
            scoreBadge.textContent = item.score.toFixed(1);
            scoreBadge.title = `Score: ${item.score.toFixed(2)}`;
            rightDiv.appendChild(scoreBadge);
        }

        const btnCopy = document.createElement('button');
        btnCopy.className = 'btn-copy-row';
        btnCopy.textContent = 'COPY';
        btnCopy.title = 'Copy anagram';
        btnCopy.onclick = (e) => {
            e.stopPropagation();
            navigator.clipboard.writeText(item.text);
            showToast(`COPIED: "${item.text}"`);
        };
        rightDiv.appendChild(btnCopy);

        row.appendChild(rightDiv);
        el.resultsGrid.appendChild(row);
    }

    // Update pagination controls
    updatePaginationUI(totalPages);
    updateSelectionUI();
}

function renderWordExplorerPanel() {
    const wordFacets = state.wordFacets;
    el.wordExplorerList.innerHTML = '';

    if (wordFacets.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'word-explorer-empty';
        empty.textContent = '[ NO WORDS MATCH ]';
        el.wordExplorerList.appendChild(empty);
        return;
    }

    const activeFilters = getActiveFilterDefinitions();

    for (const { word, count } of wordFacets) {
        const isSelected = state.wordFilters.has(word);
        const wordDef = activeFilters.find(f => f.type === 'word' && f.key === word);
        const colorClass = isSelected && wordDef ? `filter-color-${wordDef.colorIndex}` : '';

        const button = document.createElement('button');
        button.type = 'button';
        button.className = `word-chip ${isSelected ? `active ${colorClass}` : ''}`.trim();
        button.title = `${count.toLocaleString()} matching anagram${count === 1 ? '' : 's'}; click to ${isSelected ? 'remove' : 'add'} filter`;
        button.setAttribute('aria-pressed', isSelected ? 'true' : 'false');

        const wordText = document.createElement('span');
        wordText.className = 'word-chip-text';
        wordText.textContent = word;

        const countText = document.createElement('span');
        countText.className = 'word-chip-count';
        countText.textContent = count.toLocaleString();

        button.append(wordText, countText);
        button.addEventListener('click', () => {
            if (state.wordFilters.has(word)) {
                state.wordFilters.delete(word);
            } else {
                state.wordFilters.add(word);
            }
            state.currentPage = 1;
            applyResultFilter();
        });
        el.wordExplorerList.appendChild(button);
    }
}

// Setup Event Listeners
function setupEventListeners() {
    // Sliders
    el.minWords.addEventListener('input', (e) => {
        const val = parseInt(e.target.value, 10);
        el.minWordsVal.textContent = val;
        if (val > parseInt(el.maxWords.value, 10)) {
            el.maxWords.value = val;
            el.maxWordsVal.textContent = val;
        }
        debouncedSolve();
    });

    el.maxWords.addEventListener('input', (e) => {
        const val = parseInt(e.target.value, 10);
        el.maxWordsVal.textContent = val;
        if (val < parseInt(el.minWords.value, 10)) {
            el.minWords.value = val;
            el.minWordsVal.textContent = val;
        }
        validateIncludeWords();
        debouncedSolve();
    });

    el.minWordLen.addEventListener('input', (e) => {
        const val = parseInt(e.target.value, 10);
        el.minWordLenVal.textContent = val;
        if (val > parseInt(el.maxWordLen.value, 10)) {
            el.maxWordLen.value = val;
            el.maxWordLenVal.textContent = val;
        }
        debouncedSolve();
    });

    el.maxWordLen.addEventListener('input', (e) => {
        const val = parseInt(e.target.value, 10);
        el.maxWordLenVal.textContent = val;
        if (val < parseInt(el.minWordLen.value, 10)) {
            el.minWordLen.value = val;
            el.minWordLenVal.textContent = val;
        }
        debouncedSolve();
    });

    // Score Mode & Checkboxes auto-update
    el.scoreMode.addEventListener('change', () => {
        const modeName = el.scoreMode.value.toUpperCase();
        el.lcdModeDisplay.textContent = `MODE: ${modeName}${el.useScoring.checked ? '' : ' (NOSCORE)'}`;
        debouncedSolve();
    });

    el.useScoring.addEventListener('change', () => {
        const modeName = el.scoreMode.value.toUpperCase();
        el.lcdModeDisplay.textContent = `MODE: ${modeName}${el.useScoring.checked ? '' : ' (NOSCORE)'}`;
        debouncedSolve();
    });

    el.noConsonants.addEventListener('change', debouncedSolve);
    el.frequentFirst.addEventListener('change', debouncedSolve);
    el.linguisticReorder.addEventListener('change', debouncedSolve);
    el.maxSolutions.addEventListener('change', debouncedSolve);
    el.timeoutSeconds.addEventListener('change', debouncedSolve);
    el.unlimitedSearch.addEventListener('change', () => {
        updateUnlimitedControls();
        debouncedSolve();
    });
    el.includeFrequencyWords.addEventListener('change', reloadSources);

    el.includeAnyWords.addEventListener('input', debouncedSolve);
    el.includeWords.addEventListener('input', () => {
        validateIncludeWords();
        debouncedSolve();
    });
    el.excludeWords.addEventListener('input', () => queueExcludeValidation(false));
    el.excludeWords.addEventListener('keydown', event => {
        if (event.key === 'Enter') {
            event.preventDefault();
            queueExcludeValidation(true);
        }
    });
    el.excludeWords.addEventListener('blur', () => queueExcludeValidation(true));
    el.extraWords.addEventListener('input', debouncedSolve);
    el.positiveRegex.addEventListener('input', debouncedSolve);
    el.negativeRegex.addEventListener('input', debouncedSolve);

    // Phrase input
    el.phraseInput.addEventListener('input', (e) => {
        updateCharTally(e.target.value);
        validateIncludeWords();
        debouncedSolve();
    });

    el.phraseInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
            triggerSolve();
        }
    });

    el.btnClear.addEventListener('click', () => {
        el.phraseInput.value = '';
        updateCharTally('');
        el.phraseInput.focus();
    });

    el.btnSolve.addEventListener('click', triggerSolve);

    // In-results search
    el.resultsSearch.addEventListener('input', () => {
        state.currentPage = 1;
        applyResultFilter();
    });

    el.resultsSearch.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
            e.preventDefault();
            const val = el.resultsSearch.value.trim();
            if (val) {
                addFilterPill(val, el.filterRegexMode ? el.filterRegexMode.checked : false);
                el.resultsSearch.value = '';
            }
        }
    });

    if (el.filterRegexMode) {
        el.filterRegexMode.addEventListener('change', () => {
            state.currentPage = 1;
            applyResultFilter();
        });
    }

    el.mixWordCounts.addEventListener('change', () => {
        if (el.mixWordCounts.checked) {
            state.currentTab = 'all';
            if (!el.useScoring.checked) {
                el.useScoring.checked = true;
                el.lcdModeDisplay.textContent = `MODE: ${el.scoreMode.value.toUpperCase()}`;
                debouncedSolve();
            }
        }
        el.tabsContainer.classList.toggle('hidden', el.mixWordCounts.checked);
        state.currentPage = 1;
        updateTabActive();
        applyResultFilter();
    });

    el.btnToggleWordExplorer.addEventListener('click', () => toggleWordExplorer());
    el.btnCloseWordExplorer.addEventListener('click', () => toggleWordExplorer(false));
    el.btnClearWordFilters.addEventListener('click', () => {
        state.wordFilters.clear();
        state.currentPage = 1;
        applyResultFilter();
        showToast('WORD FILTERS CLEARED');
    });

    // Pagination Controls
    if (el.btnFirstPage) el.btnFirstPage.addEventListener('click', () => goToPage(1));
    if (el.btnJumpPrev10) el.btnJumpPrev10.addEventListener('click', () => goToPage(state.currentPage - 10));
    if (el.btnPrevPage) el.btnPrevPage.addEventListener('click', () => goToPage(state.currentPage - 1));
    if (el.btnNextPage) el.btnNextPage.addEventListener('click', () => goToPage(state.currentPage + 1));
    if (el.btnJumpNext10) el.btnJumpNext10.addEventListener('click', () => goToPage(state.currentPage + 10));
    if (el.btnLastPage) el.btnLastPage.addEventListener('click', () => {
        const total = Math.ceil(state.filteredResults.length / state.pageSize) || 1;
        goToPage(total);
    });

    if (el.pageJumpInput) {
        el.pageJumpInput.addEventListener('keydown', (e) => {
            if (e.key === 'Enter') {
                e.preventDefault();
                goToPage(el.pageJumpInput.value);
                el.pageJumpInput.blur();
            }
        });
        el.pageJumpInput.addEventListener('blur', () => {
            goToPage(el.pageJumpInput.value);
        });
    }

    // Keyboard navigation (PageUp/Down, Home, End, Left, Right arrows when not in an input)
    window.addEventListener('keydown', (e) => {
        const active = document.activeElement;
        if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA' || active.tagName === 'SELECT')) {
            return;
        }
        const totalPages = Math.ceil(state.filteredResults.length / state.pageSize) || 1;
        if (e.key === 'ArrowLeft') {
            e.preventDefault();
            goToPage(state.currentPage - 1);
        } else if (e.key === 'ArrowRight') {
            e.preventDefault();
            goToPage(state.currentPage + 1);
        } else if (e.key === 'PageUp') {
            e.preventDefault();
            goToPage(state.currentPage - 10);
        } else if (e.key === 'PageDown') {
            e.preventDefault();
            goToPage(state.currentPage + 10);
        } else if (e.key === 'Home') {
            e.preventDefault();
            goToPage(1);
        } else if (e.key === 'End') {
            e.preventDefault();
            goToPage(totalPages);
        }
    });

    // Selection buttons
    el.btnCopySelected.addEventListener('click', () => {
        if (state.selectedAnagrams.size === 0) return;
        const text = Array.from(state.selectedAnagrams).join('\n');
        navigator.clipboard.writeText(text);
        showToast(`COPIED ${state.selectedAnagrams.size} SELECTED`);
    });

    el.btnClearSelection.addEventListener('click', () => {
        state.selectedAnagrams.clear();
        updateSelectionUI();
        renderCurrentPage();
        showToast('SELECTION CLEARED');
    });

    // Batch Exports
    el.btnCopyAll.addEventListener('click', () => {
        if (state.allResults.length === 0) return;
        const text = state.allResults.map(r => r.text).join('\n');
        navigator.clipboard.writeText(text);
        showToast(`COPIED ALL (${state.allResults.length.toLocaleString()})`);
    });

    el.btnExportTxt.addEventListener('click', () => {
        if (state.allResults.length === 0) return;
        const text = state.allResults.map(r => r.text).join('\n');
        const blob = new Blob([text], { type: 'text/plain;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `anagrams_${state.currentPhrase.replace(/\s+/g, '_')}.txt`;
        a.click();
        URL.revokeObjectURL(url);
    });

    el.btnExportJson.addEventListener('click', () => {
        if (state.allResults.length === 0) return;
        const json = JSON.stringify(state.allResults, null, 2);
        const blob = new Blob([json], { type: 'application/json;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `anagrams_${state.currentPhrase.replace(/\s+/g, '_')}.json`;
        a.click();
        URL.revokeObjectURL(url);
    });

    // About
    if (el.btnAbout) {
        el.btnAbout.addEventListener('click', () => {
            alert("ANAGRAM-RS v1.0\n\nHigh-performance WebAssembly multi-word anagram solver.\n\nClick any anagram to highlight/select it, then click 'Copy Selected' to copy your favorite anagrams to clipboard!");
        });
    }

    // Wordlist quick selectors (NONE, DEFAULT) and ONLY buttons
    if (el.btnWordlistsNone) {
        el.btnWordlistsNone.addEventListener('click', () => {
            for (const cb of el.wordlistCheckboxes) cb.checked = false;
            reloadSources();
        });
    }

    if (el.btnWordlistsDefault) {
        el.btnWordlistsDefault.addEventListener('click', () => {
            for (const cb of el.wordlistCheckboxes) cb.checked = cb.defaultChecked;
            reloadSources();
        });
    }

    document.querySelectorAll('.btn-only-wordlist').forEach(btn => {
        btn.addEventListener('click', (e) => {
            e.preventDefault();
            e.stopPropagation();
            const targetVal = btn.dataset.value;
            for (const cb of el.wordlistCheckboxes) {
                cb.checked = (cb.value === targetVal);
            }
            reloadSources();
        });
    });

    // Combined wordlists and independent frequency source.
    for (const checkbox of el.wordlistCheckboxes) {
        checkbox.addEventListener('change', reloadSources);
    }

    el.customWordlistUpload.addEventListener('change', async event => {
        const files = Array.from(event.target.files || []);
        if (files.length === 0) return;

        const loaded = await Promise.all(files.map(async (file, index) => ({
            id: `${Date.now()}-${index}-${file.name}`,
            name: file.name,
            text: await file.text(),
            enabled: true,
        })));
        state.customWordlists.push(...loaded);
        event.target.value = '';
        renderCustomWordlists();
        reloadSources();
    });

    el.frequencySelect.addEventListener('change', () => {
        const custom = el.frequencySelect.value === 'custom';
        el.customFrequencyUpload.style.display = custom ? 'block' : 'none';
        if (!custom) {
            el.frequencyFileName.textContent = '';
            reloadSources();
        }
        else if (state.customFrequency) reloadSources();
        else {
            state.isReady = false;
            el.btnSolve.disabled = true;
            el.statusText.textContent = 'SELECT FREQUENCY FILE';
        }
    });

    el.customFrequencyUpload.addEventListener('change', async event => {
        const file = event.target.files?.[0];
        if (!file) return;
        state.customFrequency = { name: file.name, text: await file.text() };
        el.frequencyFileName.textContent = `USING: ${file.name}`;
        event.target.value = '';
        reloadSources();
    });

    // Window Resize -> Dynamically recalculate page size for zero-scroll layout
    let resizeTimer = null;
    window.addEventListener('resize', () => {
        clearTimeout(resizeTimer);
        resizeTimer = setTimeout(() => {
            renderCurrentPage();
        }, 80);
    });
}

// App startup
document.addEventListener('DOMContentLoaded', () => {
    setupEventListeners();
    updateCharTally(el.phraseInput.value);
    updateUnlimitedControls();
    el.lcdModeDisplay.textContent = `MODE: ${el.scoreMode.value.toUpperCase()}${el.useScoring.checked ? '' : ' (NOSCORE)'}`;
    renderCustomWordlists();
    renderFilterPills();
    updateWordExplorerUI(state.wordFacets);
    renderWordExplorerPanel();
    if (el.phraseInput) {
        el.phraseInput.focus();
        el.phraseInput.select();
    }
    initWorker();
});
