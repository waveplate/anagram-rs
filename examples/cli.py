#!/usr/bin/env python3
"""
Example CLI tool using the anagram_rs library.
This script demonstrates how to load a dictionary and find anagrams efficiently.
The argument names are designed to match the 'anagram' binary CLI.
"""

import argparse
import sys
import time
from anagram_rs import AnagramSolver

def main():
    parser = argparse.ArgumentParser(description="High-performance Anagram Solver CLI")
    parser.add_argument("phrase", help="The phrase to find anagrams for")
    
    # Matching binary CLI arguments
    parser.add_argument("-d", "--dict", help="Path to the primary dictionary file")
    parser.add_argument("-f", "--freq", help="Path to a word frequency list")
    
    parser.add_argument("-w", "--min-words", type=int, default=1, help="Minimum number of words in a solution")
    parser.add_argument("-W", "--max-words", type=int, default=4, help="Maximum number of words in a solution")
    
    parser.add_argument("-l", "--min-length", type=int, default=1, help="Minimum length of any individual word")
    parser.add_argument("-L", "--max-length", type=int, default=30, help="Maximum length of any individual word")
    
    parser.add_argument("-p", "--pos-regexp", nargs="+", help="Positive regex patterns (must match)")
    parser.add_argument("-n", "--neg-regexp", nargs="+", help="Negative regex patterns (must not match)")
    
    parser.add_argument("-i", "--include", nargs="+", help="Words that MUST be included")
    parser.add_argument("-e", "--exclude", nargs="+", help="Words that MUST NOT be included")
    
    parser.add_argument("-s", "--max-solutions", type=int, default=100000, help="Limit the number of solutions found")
    parser.add_argument("-t", "--timeout", type=float, default=30.0, help="Stop searching after this many seconds")
    
    parser.add_argument("-S", "--score", action="store_true", help="Enable frequency-based scoring and sorting")
    parser.add_argument("--frequent-first", action="store_true",
                        help="Search common words first (requires --freq)")
    parser.add_argument("-m", "--mode", choices=["average", "word", "adjusted"], default="average", 
                        help="Scoring mode: average (default), word, or adjusted")
    
    parser.add_argument("-G", "--linguistic", action="store_true", help="Reorder words linguistically")
    parser.add_argument("-y", "--no-consonants", action="store_true", help="Skip words with no vowels")

    args = parser.parse_args()

    # Determine dictionary source
    if not args.dict:
        # Fallback to a common path if not provided
        import os
        for p in ["/usr/share/dict/words", "/usr/share/dict/american-english"]:
            if os.path.exists(p):
                args.dict = p
                break
        
        if not args.dict:
            print("[!] Error: No dictionary provided and no default found at /usr/share/dict/words")
            sys.exit(1)

    print(f"[*] Loading dictionary: {args.dict}...")
    try:
        start_init = time.time()
        # Strictly named factory method
        solver = AnagramSolver.from_file(path=args.dict)
        init_duration = time.time() - start_init
        print(f"[+] Loaded in {init_duration:.4f}s")
    except Exception as e:
        print(f"[!] Error loading dictionary: {e}")
        sys.exit(1)

    if args.freq:
        print(f"[*] Loading frequencies: {args.freq}...")
        try:
            with open(args.freq, "r", encoding="utf-8", errors="ignore") as f:
                solver.set_freq(f.read())
            print("[+] Frequencies loaded")
        except Exception as e:
            print(f"[!] Warning: Could not load frequencies: {e}")

    print(f"[*] Solving for: '{args.phrase}'...")
    start_solve = time.time()
    
    # solver.solve() arguments in Rust also match these names now
    results = solver.solve(
        phrase=args.phrase,
        min_words=args.min_words,
        max_words=args.max_words,
        min_word_len=args.min_length,
        max_word_len=args.max_length,
        timeout=args.timeout,
        max_sols=args.max_solutions,
        pos_reg=args.pos_regexp,
        neg_reg=args.neg_regexp,
        inc=args.include,
        exc=args.exclude,
        score=args.score or bool(args.freq),
        mode=args.mode,
        linguistic=args.linguistic,
        no_consonants=args.no_consonants,
        frequent_first=args.frequent_first
    )
    
    solve_duration = time.time() - start_solve
    print(f"[+] Found {len(results)} solutions in {solve_duration:.4f}s\n")

    if not results:
        print("No anagrams found.")
        return

    # Print top results
    for i, res in enumerate(results[:100]):
        if isinstance(res, dict):
            print(f"{i+1:3}: [{res['score']:.2f}] {res['text']}")
        else:
            print(f"{i+1:3}: {' '.join(res)}")
    
    if len(results) > 100:
        print(f"\n... and {len(results) - 100} more (limited display)")

if __name__ == "__main__":
    main()
