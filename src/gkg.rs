//! Parse tab-delimited GKG 2.x records; offset indices follow GKG 2.0 codebook.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub tone: f64,
    pub positive: f64,
    pub negative: f64,
    pub polarity: f64,
}
pub struct Record<'a> {
    pub document: &'a str,
    pub organizations: &'a str,
    pub tone: Tone,
}
pub fn parse(line: &str) -> Option<Record<'_>> {
    let columns: Vec<_> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
    if columns.len() < 16 || columns[4].is_empty() { return None; }
    let mut scores = columns[15].split(',');
    let tone = scores.next()?.parse::<f64>().ok()?;
    let positive = scores.next()?.parse::<f64>().ok()?;
    let negative = scores.next()?.parse::<f64>().ok()?;
    let polarity = scores.next()?.parse::<f64>().ok()?;
    if ![tone, positive, negative, polarity].into_iter().all(f64::is_finite)
        || !(-100.0..=100.0).contains(&tone)
        || ![positive, negative, polarity].into_iter()
             .all(|n| (0.0..=100.0).contains(&n))
    { return None; }
    Some(Record {
        document: columns[4],
        organizations: columns[13],
        tone: Tone { tone, positive, negative, polarity },
    })
}
