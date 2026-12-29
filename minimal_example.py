from anagram_rs import AnagramSolver

# 1. Recommended: Load from a file path (Named arg required)
# solver = AnagramSolver.from_file(path="/usr/share/dict/words")

# 2. Or load directly from text (Named arg required)
solver = AnagramSolver.from_text(text="apple\npeach\nbanana\nrust\nstar")

# 3. All search constraints are passed to solve()
solutions = solver.solve("ruststar", min_word_len=2, max_words=2)

for sol in solutions:
    print(" ".join(sol))
