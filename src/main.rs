use std::error::Error;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn arg(args: &[String], name: &str) -> Result<String> {
    let i = args.iter().position(|x| x == name).ok_or_else(|| format!("missing {name}"))?;
    args.get(i + 1).filter(|x| !x.starts_with("--")).cloned()
        .ok_or_else(|| format!("missing value for {name}").into())
}
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("fetch") => gdelthist::download::run(
            &arg(&args, "--from")?, &arg(&args, "--to")?,
            Path::new(&arg(&args, "--dir")?), arg(&args, "--max-files")?.parse()?,
        ),
        Some("export") => gdelthist::export::run(
            Path::new(&arg(&args, "--entities")?),
            Path::new(&arg(&args, "--input-dir")?),
            Path::new(&arg(&args, "--output")?),
            match args.iter().position(|x| x == "--lag-days") {
                Some(i) => args.get(i + 1).ok_or("missing --lag-days value")?.parse()?,
                None => 1,
            },
        ),
        _ => {
            println!("Usage:\n  gdelthist fetch --from YYYYMMDD --to YYYYMMDD --max-files N --dir data/gkg\n  gdelthist export --entities config/entities.csv --input-dir data/gkg --output results/sentiment.csv [--lag-days 1]");
            Ok(())
        },
    }
}
