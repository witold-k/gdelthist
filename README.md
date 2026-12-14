# gdelthist

Rust project for historical GDELT 2.0 Global Knowledge Graph (GKG) ingestion and
entity-level news sentiment. This is general news infrastructure, not a financial model.

## Getting GDELT data

The official GDELT manifest indexes 15-minute archive batches. The downloader
restricts itself to GKG files and verifies every downloaded ZIP against the
manifest's size and MD5. Archives are cached in ignored `data/`.

```sh
cargo run --release -- fetch --from 20261201 --to 20261201 --max-files 96 --dir data/gkg
```

Rerunning skips verified files and downloads further batches, up to 96 *new*
files per invocation. A typical complete day has approximately 96 batches.
Use narrow date ranges to avoid unexpected download volume.

## Export for symbolhist

The entity mapping CSV has exactly two columns: `symbol,organization`.
Aliases are case-insensitive exact GKG organization matches, not substrings.
See `config/entities.example.csv`; it is illustrative, not verified entity resolution.

```sh
cargo run --release -- export \
  --entities config/entities.example.csv \
  --input-dir data/gkg \
  --output results/symbolhist_sentiment.csv \
  --lag-days 1
```

The CSV interchange schema is:

```text
date,symbol,sentiment_tone_mean,sentiment_positive_mean,sentiment_negative_mean,sentiment_polarity_mean,sentiment_tone_stddev,sentiment_articles
```

Dates are generated from the UTC GDELT **archive batch date plus the lag**
(default: one calendar day), not an article's event date. This reduces
look-ahead from after-close coverage; consumers still need to verify actual
availability against their stock close time and tolerate processing delays.
No rows are emitted for entity/day pairs without observed articles; **missing
does not mean neutral**. One unique document counts once per matching symbol.
Tone and the three other averages are *whole-document* GKG metrics, not
entity-specific FinBERT classifications. `sentiment_articles` is the matched
document count; `sentiment_tone_stddev` is the population standard deviation.

Archive inputs can be GKG ZIP files or extracted `.gkg.csv` tab-separated
files named `YYYYMMDDHHMMSS.gkg.csv[.zip]`; files are sorted chronologically.
Duplicate document identifiers are retained at their earliest observed batch.
The exporter streams source rows, retaining only matched identifiers and
daily aggregates in memory. It does not redistribute article text.

**Integration status:** this command creates a stable exchange CSV, but
`symbolhist` does not yet have a consumer for these columns. Importing
the CSV as historical features requires a separate change to `symbolhist`.

## Caveats

Organization aliases may be ambiguous; documents discussing a company might
contain positive language about something unrelated. Different URLs can
represent syndicated duplicates. Coverage depends on the evolving GDELT
source universe and language processing. Daily rollups can conceal intraday
information. Do not equate GKG tone with expected stock price direction.

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Documentation and attribution

- https://www.gdeltproject.org/data.html
- https://data.gdeltproject.org/documentation/GDELT-Global_Knowledge_Graph_Codebook-V2.pdf
- https://data.gdeltproject.org/gdeltv2/masterfilelist.txt

Source metadata is from the GDELT Project. The export only contains derived
numerical measures and symbol labels.
