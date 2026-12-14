//! Export point-in-time-lagged daily organization sentiment for symbolhist.
use crate::gkg::{self, Tone};
use chrono::{Duration, NaiveDate};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct Aggregate { n: u64, sum: [f64; 4], tone_squares: f64 }
impl Aggregate {
    fn push(&mut self, value: Tone) {
        self.n += 1;
        for (sum, x) in self.sum.iter_mut()
            .zip([value.tone, value.positive, value.negative, value.polarity])
        { *sum += x; }
        self.tone_squares += value.tone * value.tone;
    }
    fn mean(&self, i: usize) -> f64 { self.sum[i] / self.n as f64 }
    fn stddev(&self) -> f64 {
        (self.tone_squares / self.n as f64 - self.mean(0).powi(2)).max(0.0).sqrt()
    }
}
fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}
fn aliases(path: &Path) -> Result<HashMap<String, BTreeSet<String>>> {
    let mut csv = csv::Reader::from_path(path)?;
    if csv.headers()?.iter().collect::<Vec<_>>() != ["symbol", "organization"] {
        return Err("expected entity CSV header: symbol,organization".into());
    }
    let mut aliases: HashMap<String, BTreeSet<String>> = HashMap::new();
    for row in csv.records() {
        let row = row?;
        let symbol = row.get(0).unwrap_or("").trim();
        let org = normalize(row.get(1).unwrap_or(""));
        if symbol.is_empty() || org.is_empty() ||
           !symbol.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-') {
            return Err("invalid symbol/organization alias".into());
        }
        aliases.entry(org).or_default().insert(symbol.to_string());
    }
    if aliases.is_empty() { return Err("no aliases configured".into()); }
    Ok(aliases)
}
fn batch_date(path: &Path) -> Result<NaiveDate> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("bad filename")?;
    let ts = name.split('.').next().unwrap_or("");
    if ts.len() != 14 || !ts.bytes().all(|b| b.is_ascii_digit()) ||
       !(name.ends_with(".gkg.csv") || name.ends_with(".gkg.csv.zip")) {
        return Err(format!("invalid GKG batch filename: {name}").into());
    }
    Ok(NaiveDate::parse_from_str(&ts[..8], "%Y%m%d")?)
}
fn ingest<R: BufRead>(
    mut reader: R, date: NaiveDate,
    aliases: &HashMap<String, BTreeSet<String>>,
    seen: &mut HashSet<String>,
    result: &mut BTreeMap<(NaiveDate, String), Aggregate>,
    counts: &mut [u64; 3],
) -> Result<()> {
    let mut line = String::new();
    while reader.read_line(&mut line)? > 0 {
        counts[0] += 1;
        if let Some(record) = gkg::parse(&line) {
            let matched: BTreeSet<String> = record.organizations.split(';')
                .filter_map(|name| aliases.get(&normalize(name)))
                .flat_map(|symbols| symbols.iter().cloned())
                .collect();
            if !matched.is_empty() && seen.insert(record.document.to_string()) {
                counts[2] += 1;
                for symbol in matched {
                    result.entry((date, symbol)).or_default().push(record.tone);
                }
            }
        } else { counts[1] += 1; }
        line.clear();
    }
    Ok(())
}
pub fn run(entities: &Path, input_dir: &Path, output: &Path, lag_days: i64) -> Result<()> {
    if !(1..=30).contains(&lag_days) { return Err("lag-days must be 1..30".into()); }
    let aliases = aliases(entities)?;
    let mut inputs: Vec<PathBuf> = fs::read_dir(input_dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(
            |n| n.ends_with(".gkg.csv.zip") || n.ends_with(".gkg.csv")))
        .collect();
    inputs.sort();
    if inputs.is_empty() { return Err("no GKG inputs in --input-dir".into()); }
    let mut seen = HashSet::new();
    let mut totals: BTreeMap<(NaiveDate, String), Aggregate> = BTreeMap::new();
    let mut counts = [0_u64; 3];
    for input in &inputs {
        let date = batch_date(input)? + Duration::days(lag_days);
        let file = File::open(input)?;
        if input.extension().is_some_and(|ext| ext == "zip") {
            let mut archive = zip::ZipArchive::new(file)?;
            if archive.len() != 1 { return Err("unexpected ZIP member count".into()); }
            ingest(BufReader::new(archive.by_index(0)?), date, &aliases,
                   &mut seen, &mut totals, &mut counts)?;
        } else {
            ingest(BufReader::new(file), date, &aliases, &mut seen, &mut totals, &mut counts)?;
        }
    }
    if let Some(parent) = output.parent() { fs::create_dir_all(parent)?; }
    let tmp = output.with_extension("tmp");
    {
        let mut writer = csv::Writer::from_path(&tmp)?;
        writer.write_record(["date", "symbol", "sentiment_tone_mean",
           "sentiment_positive_mean", "sentiment_negative_mean",
           "sentiment_polarity_mean", "sentiment_tone_stddev", "sentiment_articles"])?;
        for ((date, symbol), agg) in totals {
            writer.write_record([
                date.format("%Y-%m-%d").to_string(), symbol,
                agg.mean(0).to_string(), agg.mean(1).to_string(),
                agg.mean(2).to_string(), agg.mean(3).to_string(),
                agg.stddev().to_string(), agg.n.to_string()
            ])?;
        }
        writer.flush()?;
    }
    fs::rename(&tmp, output)?;
    eprintln!("batches={} rows={} invalid={} unique_matched={} output={}",
        inputs.len(), counts[0], counts[1], counts[2], output.display());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_names_and_date() {
        assert_eq!(normalize(" Microsoft   Corporation "), "microsoft corporation");
        assert_ne!(normalize("Apple"), normalize("Apple Bank"));
        assert_eq!(batch_date(Path::new("20261214183000.gkg.csv.zip"))
                   .unwrap().to_string(), "2026-12-14");
        assert!(batch_date(Path::new("not-a-batch.gkg.csv.zip")).is_err());
    }
}
