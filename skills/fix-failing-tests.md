---
name: fix-failing-tests
description: Run the tests, find the cause and fix it
---
Run the project's test command first and read the first failure carefully. Find the root cause (not just the symptom) by reading the failing test and the code under test. Make the smallest fix, re-run the tests, and repeat until they pass. Never delete or weaken a test to make it pass. Finish with what was wrong and what you changed.
