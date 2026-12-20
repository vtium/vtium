# ANSI viewer fuzz target

Run `make fuzz FUZZ_TARGETS=vtium-ansi:ansi` from the workspace root. The target reads arbitrary DOS art and SAUCE metadata, checks grid bounds, and prints the first and last rows. Only SGR controls may survive in a row. The runner appends the result to `runs.tsv`.
