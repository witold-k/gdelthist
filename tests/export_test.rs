use gdelthist::{export, gkg};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn line(document: &str, organizations: &str, tone: &str) -> String {
    let mut fields = vec![String::new(); 27];
    fields[4] = document.to_string();
    fields[13] = organizations.to_string();
    fields[15] = tone.to_string();
    fields.join("\t") + "\n"
}
fn fixture_dir() -> PathBuf {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("gdelthist-{}-{nonce}",std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}
#[test]
fn parses_official_offsets() {
    let x = line("https://example.test/a","microsoft;apple inc","-2,3,5,8,1,1,500");
    let r = gkg::parse(&x).unwrap();
    assert_eq!(r.document, "https://example.test/a");
    assert_eq!(r.organizations, "microsoft;apple inc");
    assert_eq!(r.tone.tone, -2.0);
    assert!(gkg::parse("one\ttwo").is_none());
}
#[test]
fn aggregates_exact_aliases_and_deduplicates_between_batches() {
    let dir = fixture_dir();
    let input = dir.join("data");
    fs::create_dir(&input).unwrap();
    let entities = dir.join("entities.csv");
    fs::write(&entities, "symbol,organization\nMSFT,microsoft\nMSFT,microsoft corporation\nAAPL,apple inc\n").unwrap();
    fs::write(input.join("20261201120000.gkg.csv"),
        line("https://example.test/a","microsoft;apple inc","-2,3,5,8,1,1,500") +
        &line("https://example.test/b","microsoft;microsoft corporation","4,6,2,8,1,1,700") +
        &line("https://example.test/c","apple bank","100,100,0,100,1,1,200")
    ).unwrap();
    fs::write(input.join("20261201121500.gkg.csv"),
        line("https://example.test/a","microsoft","10,10,0,10,1,1,500")
    ).unwrap();
    let output = dir.join("result.csv");
    export::run(&entities, &input, &output, 1).unwrap();
    let mut csv = csv::Reader::from_path(&output).unwrap();
    let rows: Vec<_> = csv.records().map(|x| x.unwrap()).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(0), Some("2026-12-02"));
    assert_eq!(rows[0].get(1), Some("AAPL"));
    assert_eq!(rows[0].get(2), Some("-2"));
    assert_eq!(rows[0].get(7), Some("1"));
    assert_eq!(rows[1].get(1), Some("MSFT"));
    assert_eq!(rows[1].get(2), Some("1"));
    assert_eq!(rows[1].get(7), Some("2"));
    fs::remove_dir_all(dir).unwrap();
}
