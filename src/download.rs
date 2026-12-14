//! Bounded, resumable GKG downloader; checksum official manifest entries.
use md5::{Digest, Md5};
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MANIFEST: &str = "https://data.gdeltproject.org/gdeltv2/masterfilelist.txt";

#[derive(Clone, Debug)]
struct Entry { size: u64, hash: String, url: String, filename: String, day: String }
fn parse_entry(line: &str) -> Option<Entry> {
    let mut parts = line.split_whitespace();
    let size = parts.next()?.parse::<u64>().ok()?;
    let hash = parts.next()?.to_ascii_lowercase();
    let url = parts.next()?;
    if parts.next().is_some() || hash.len() != 32 ||
       !hash.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let name = url.strip_prefix("http://data.gdeltproject.org/gdeltv2/")
        .or_else(|| url.strip_prefix("https://data.gdeltproject.org/gdeltv2/"))?;
    if !name.ends_with(".gkg.csv.zip") || name.len() != 14 + ".gkg.csv.zip".len()
        || !name[..14].bytes().all(|b| b.is_ascii_digit()) { return None; }
    Some(Entry { size, hash, filename: name.to_string(),
        url: format!("https://data.gdeltproject.org/gdeltv2/{name}"),
        day: name[..8].to_string() })
}
fn digest_file(path: &Path) -> Result<(u64, String)> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut hash = Md5::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 65536];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 { break; }
        size += n as u64;
        hash.update(&buffer[..n]);
    }
    Ok((size, format!("{:x}", hash.finalize())))
}
fn fetch(entry: &Entry, dir: &Path) -> Result<bool> {
    let output = dir.join(&entry.filename);
    if output.is_file() {
        let (size, hash) = digest_file(&output)?;
        if size == entry.size && hash == entry.hash { return Ok(false); }
    }
    let tmp = dir.join(format!("{}.part", entry.filename));
    let result = (|| -> Result<()> {
        let response = ureq::get(&entry.url).call()?;
        let mut reader = response.into_body().into_reader();
        let mut file = File::create(&tmp)?;
        let mut size = 0_u64;
        let mut hash = Md5::new();
        let mut buffer = [0_u8; 65536];
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 { break; }
            file.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            size += n as u64;
            if size > entry.size { return Err("download exceeds manifest size".into()); }
        }
        file.flush()?;
        if size != entry.size || format!("{:x}", hash.finalize()) != entry.hash {
            return Err(format!("GKG archive integrity mismatch: {}", entry.filename).into());
        }
        if zip::ZipArchive::new(File::open(&tmp)?)?.len() != 1 {
            return Err("archive contains unexpected number of files".into());
        }
        fs::rename(&tmp, &output)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result?;
    Ok(true)
}
pub fn run(from: &str, to: &str, dir: &Path, max_files: usize) -> Result<()> {
    fn valid(date: &str) -> bool {
        date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit())
            && chrono::NaiveDate::parse_from_str(date, "%Y%m%d").is_ok()
    }
    if !valid(from) || !valid(to) || from > to || !(1..=10000).contains(&max_files) {
        return Err("expected --from YYYYMMDD --to YYYYMMDD --max-files 1..10000".into());
    }
    fs::create_dir_all(dir)?;
    let response = ureq::get(MANIFEST).call()?;
    let mut entries = Vec::new();
    for line in BufReader::new(response.into_body().into_reader()).lines() {
        if let Some(entry) = parse_entry(&line?)
            && entry.day.as_str() >= from && entry.day.as_str() <= to
        {
            entries.push(entry);
        }
    }
    entries.sort_by(|a,b| a.filename.cmp(&b.filename));
    let total = entries.len();
    let mut new_files = 0_usize;
    let mut cached = 0_usize;
    for entry in entries {
        if new_files >= max_files { break; }
        if fetch(&entry, dir)? { new_files += 1; } else { cached += 1; }
    }
    eprintln!("matched={total} downloaded={new_files} cached={cached} dir={}",dir.display());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_filters_out_non_gkg_or_untrusted_urls() {
        let data="7870640 668b23852862c57c644c8ad26e5fa2f4 http://data.gdeltproject.org/gdeltv2/20261214183000.gkg.csv.zip";
        let e=parse_entry(data).unwrap();
        assert_eq!(e.filename, "20261214183000.gkg.csv.zip");
        assert_eq!(e.day, "20261214");
        assert_eq!(e.size, 7870640);
        assert!(parse_entry(&data.replace("gkg.csv", "export.CSV")).is_none());
        assert!(parse_entry(&data.replace("data.gdeltproject.org", "example.com")).is_none());
    }
}
