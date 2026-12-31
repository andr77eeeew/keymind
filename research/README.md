# Research

`experiments/` holds one file for each experiment. The question, the method and the criteria are written
before the first run, and the results are added after it, also when they are disappointing.

The numbers come from `brain-bench`, which runs the code of the app on a journal (ADR-0030):

```bash
cargo run --release --manifest-path src-tauri/Cargo.toml --example brain-bench -- <journal folder or exported ZIP>
```

With `typists` instead of a journal it runs experiment 0002 on made-up typists.

It never writes to the journal. Journals and exports hold personal data and are never committed
(`research/data/` and `research/exports/` are ignored), and only totals go into these files.
