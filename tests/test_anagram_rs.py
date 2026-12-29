import pytest
from anagram_rs import AnagramSolver


@pytest.fixture
def solver():
    words = "binary\nbrains\nrainy\nruns\nany\nin\napple\npeach\nrust\nstar\nfast\nbanana\npear"
    # Using strictly named factory method
    return AnagramSolver.from_text(text=words)

def test_solver_must_include(solver):
    # Testing pre-subtraction and mandatory inclusion
    # min_word_len=1 moved here from constructor
    results = solver.solve("applepear", inc=["apple"], min_words=2, min_word_len=1)
    flattened = [" ".join(sol) for sol in results]
    assert "apple pear" in flattened

def test_solver_include_any(solver):
    results = solver.solve("ruststar", inc_any=["rust"], min_word_len=4, max_word_len=4)
    flattened = [" ".join(sol) for sol in results]
    assert "rust star" in flattened

def test_solver_must_exclude(solver):
    # binary is in dict, but we exclude it
    results = solver.solve("binary", exc=["binary"], min_word_len=1)
    assert len(results) == 0

def test_solver_length_constraints(solver):
    # Only want words with length 4
    results = solver.solve("ruststar", min_word_len=4, max_word_len=4)
    for sol in results:
        for word in sol:
            assert len(word) == 4
    flattened = [" ".join(sol) for sol in results]
    assert "rust star" in flattened

def test_solver_regex(solver):
    # positive and negative regexp
    results = solver.solve("ruststar", 
                           pos_reg=["^r.*", ".*r$"], 
                           neg_reg=["star"])
    # "rust star" matches positive but "star" matches negative, so it should be filtered out.
    assert len(results) == 0

def test_solver_scoring_and_linguistic():
    solver = AnagramSolver.from_text(text="fast\ncar\nrust\nstar")
    solver.set_freq("car\nfast\nstar\nrust\n")
    assert solver.word_count() == 4
    assert solver.freq_count() == 4
    assert solver.has_word("fast")

    scored = solver.solve("fastcar", min_word_len=3, score=True, mode="word", linguistic=True)
    assert len(scored) == 1
    assert isinstance(scored[0], dict)
    assert scored[0]["words"] == ["fast", "car"]
    assert scored[0]["score"] > 0.0
