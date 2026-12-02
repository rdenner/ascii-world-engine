//! Cost reporting: per-provider-call usage records appended to `worlds/<name>/usage.jsonl`.
//!
//! The log is append-only runtime data like frame history. One JSON line per completed
//! call, uniform shape:
//! `{"ts":<epoch s>,"outcome":"frame"|"stood-still"|"error","frame":<n|null>,
//!   "tokens":{"prompt":..,"completion":..,"reasoning":..,"total":..}|null,
//!   "cost_usd":<f64|null>,"error":"<msg>"|null}`

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::provider::Usage;

/// Width of the "recent" window in the cost summary (rolling, no timezone math —
/// design.md decision 2).
pub const DAY_SECS: u64 = 24 * 60 * 60;

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// USD cost of one call from configured prices (USD per 1M tokens). Reasoning tokens sit
/// inside `completion_tokens` and are never added again. Needs the in/out split: a
/// total-only report cannot be priced faithfully, so it costs nothing here.
pub fn cost_usd(usage: &Usage, price_in: Option<f64>, price_out: Option<f64>) -> Option<f64> {
    let (price_in, price_out) = (price_in?, price_out?);
    let prompt = usage.prompt_tokens?;
    let completion = usage.completion_tokens?;
    Some(prompt as f64 / 1_000_000.0 * price_in + completion as f64 / 1_000_000.0 * price_out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRecord {
    /// Epoch seconds (no chrono in the agreed crate set; jq's `todate` renders ISO).
    pub ts: u64,
    /// `"frame"`, `"stood-still"`, or `"error"`.
    pub outcome: String,
    /// Frame number when a frame was written; null for stand-stills and errors.
    pub frame: Option<u32>,
    /// Token split when the provider reported usage; null on errors.
    pub tokens: Option<Tokens>,
    /// Computed cost when prices are configured and the split is known; null otherwise.
    pub cost_usd: Option<f64>,
    /// Error message for outcome `"error"`; null otherwise.
    pub error: Option<String>,
}

/// The token split as persisted (JSON keys, not the wire names).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    #[serde(default)]
    pub prompt: Option<u64>,
    #[serde(default)]
    pub completion: Option<u64>,
    #[serde(default)]
    pub reasoning: Option<u64>,
    #[serde(default)]
    pub total: Option<u64>,
}

impl Tokens {
    fn from_usage(usage: &Usage) -> Tokens {
        Tokens {
            prompt: usage.prompt_tokens,
            completion: usage.completion_tokens,
            reasoning: usage.reasoning_tokens,
            total: usage.total_tokens,
        }
    }
}

impl UsageRecord {
    /// A completed, billed call: a written frame or a stand-still.
    pub fn call(
        ts: u64,
        outcome: &str,
        frame: Option<u32>,
        usage: Option<&Usage>,
        cost_usd: Option<f64>,
    ) -> UsageRecord {
        UsageRecord {
            ts,
            outcome: outcome.to_string(),
            frame,
            tokens: usage.map(Tokens::from_usage),
            cost_usd,
            error: None,
        }
    }

    /// A failed provider call: billed server-side perhaps, but never measurable.
    pub fn error(ts: u64, message: &str) -> UsageRecord {
        UsageRecord {
            ts,
            outcome: "error".to_string(),
            frame: None,
            tokens: None,
            cost_usd: None,
            error: Some(message.to_string()),
        }
    }
}

/// Where a world's usage log lives.
pub fn log_path(world_dir: &Path) -> PathBuf {
    world_dir.join("usage.jsonl")
}

/// Append one line. Observational bookkeeping: callers decide whether a failure here
/// fails the tick (tick.rs prints a warning and carries on).
pub fn append(world_dir: &Path, record: &UsageRecord) -> Result<()> {
    let path = log_path(world_dir);
    let line = serde_json::to_string(record).context("serialising usage record")?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("opening \"{}\"", path.display()))?;
    writeln!(file, "{line}").with_context(|| format!("writing \"{}\"", path.display()))?;
    Ok(())
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Totals {
    pub calls: u64,
    pub frames: u64,
    pub stood_still: u64,
    pub errors: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Rolling last 24 hours.
    pub recent: Totals,
    pub all: Totals,
    /// Lines that did not parse (skipped, counted, never fatal).
    pub unreadable: u64,
}

fn add(totals: &mut Totals, record: &UsageRecord) {
    totals.calls += 1;
    match record.outcome.as_str() {
        "frame" => totals.frames += 1,
        "stood-still" => totals.stood_still += 1,
        "error" => totals.errors += 1,
        _ => {}
    }
    if let Some(tokens) = &record.tokens {
        totals.prompt_tokens += tokens.prompt.unwrap_or(0);
        totals.completion_tokens += tokens.completion.unwrap_or(0);
    }
    if let Some(cost) = record.cost_usd {
        totals.cost_usd += cost;
    }
}

/// Sum the log. `now` is injected for testability; entries at `now - DAY_SECS` or later
/// count as recent.
pub fn summarize(world_dir: &Path, now: u64) -> Result<Summary> {
    let path = log_path(world_dir);
    let file =
        std::fs::File::open(&path).with_context(|| format!("reading \"{}\"", path.display()))?;
    let cutoff = now.saturating_sub(DAY_SECS);
    let mut summary = Summary::default();
    for line in BufReader::new(file).lines() {
        let line = line.with_context(|| format!("reading \"{}\"", path.display()))?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(record) = serde_json::from_str::<UsageRecord>(&line) else {
            summary.unreadable += 1;
            continue;
        };
        add(&mut summary.all, &record);
        if record.ts >= cutoff {
            add(&mut summary.recent, &record);
        }
    }
    Ok(summary)
}

/// Multi-line human summary for the `cost` verb. Cost parts appear only where costs
/// were recorded (prices configured at tick time).
pub fn format_summary(world: &str, summary: &Summary) -> String {
    let mut out = format!(
        "[{world}] cost report: {} call(s) logged",
        summary.all.calls
    );
    if summary.unreadable > 0 {
        out.push_str(&format!(
            ", {} unreadable line(s) skipped",
            summary.unreadable
        ));
    }
    out.push('\n');
    for (label, totals) in [("last 24h", summary.recent), ("all time", summary.all)] {
        out.push_str(&format!(
            "  {label}: {} call(s) — {} frame(s), {} stood still, {} error(s) — {} in / {} out",
            totals.calls,
            totals.frames,
            totals.stood_still,
            totals.errors,
            totals.prompt_tokens,
            totals.completion_tokens
        ));
        if totals.cost_usd > 0.0 {
            out.push_str(&format!(" — ${:.4}", totals.cost_usd));
        }
        out.push('\n');
    }
    if summary.all.frames > 0 && summary.all.cost_usd > 0.0 {
        out.push_str(&format!(
            "  average: ${:.4} per frame\n",
            summary.all.cost_usd / summary.all.frames as f64
        ));
    }
    out
}

/// The per-tick console line: `[world] usage: <in> in / <out> out (<r> reasoning) — $<cost>`,
/// with parts omitted when unknown and `None` when the provider reported nothing at all.
pub fn format_usage_line(
    world: &str,
    usage: Option<&Usage>,
    cost_usd: Option<f64>,
) -> Option<String> {
    let usage = usage?;
    let mut line = if let (Some(p), Some(c)) = (usage.prompt_tokens, usage.completion_tokens) {
        let mut s = format!("[{world}] usage: {p} in / {c} out");
        if let Some(r) = usage.reasoning_tokens {
            s.push_str(&format!(" ({r} reasoning)"));
        }
        s
    } else {
        let total = usage.total_tokens?;
        format!("[{world}] usage: {total} tokens")
    };
    if let Some(cost) = cost_usd {
        line.push_str(&format!(" — ${cost:.4}"));
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn usage(prompt: u64, completion: u64, reasoning: u64) -> Usage {
        Usage {
            prompt_tokens: Some(prompt),
            completion_tokens: Some(completion),
            reasoning_tokens: Some(reasoning),
            total_tokens: Some(prompt + completion),
        }
    }

    #[test]
    fn cost_usd_prices_both_parts_once() {
        // 1016 in / 917 out at $0.16 and $0.45 per 1M — reasoning is inside completion.
        let u = usage(1016, 917, 300);
        let cost = cost_usd(&u, Some(0.16), Some(0.45)).unwrap();
        let expected = 1016.0 / 1e6 * 0.16 + 917.0 / 1e6 * 0.45;
        assert!((cost - expected).abs() < 1e-9, "{cost} vs {expected}");
    }

    #[test]
    fn cost_usd_requires_prices_and_split() {
        let u = usage(100, 200, 0);
        assert_eq!(cost_usd(&u, None, Some(0.45)), None, "no input price");
        assert_eq!(cost_usd(&u, Some(0.16), None), None, "no output price");
        // 100/1M x 0.16 + 200/1M x 0.45 = 0.000106
        assert_eq!(cost_usd(&u, Some(0.16), Some(0.45)), Some(0.000106));
        // Total-only report cannot be priced faithfully.
        let total_only = Usage {
            prompt_tokens: None,
            completion_tokens: None,
            reasoning_tokens: None,
            total_tokens: Some(300),
        };
        assert_eq!(cost_usd(&total_only, Some(0.16), Some(0.45)), None);
    }

    #[test]
    fn record_round_trips_through_jsonl() {
        let record = UsageRecord {
            ts: 1_775_000_000,
            outcome: "frame".into(),
            frame: Some(4),
            tokens: Some(Tokens {
                prompt: Some(1016),
                completion: Some(917),
                reasoning: Some(300),
                total: Some(1933),
            }),
            cost_usd: Some(0.0005746),
            error: None,
        };
        let line = serde_json::to_string(&record).unwrap();
        let parsed: UsageRecord = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed, record);
        // Uniform shape: keys exist (null where unknown), as design.md specifies.
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["outcome"], "frame");
        assert_eq!(value["tokens"]["reasoning"], 300);
    }

    #[test]
    fn error_record_serialises_with_nulls() {
        let record = UsageRecord::error(1_775_000_000, "request timed out");
        let value: serde_json::Value = serde_json::to_value(&record).unwrap();
        assert_eq!(value["outcome"], "error");
        assert_eq!(value["frame"], serde_json::Value::Null);
        assert_eq!(value["tokens"], serde_json::Value::Null);
        assert_eq!(value["error"], "request timed out");
        let parsed: UsageRecord =
            serde_json::from_str(&serde_json::to_string(&record).unwrap()).unwrap();
        assert_eq!(parsed, record);
    }

    #[test]
    fn append_and_summarize_window() {
        let temp = TempDir::new("usage-summary");
        let dir = temp.path.join("w");
        std::fs::create_dir_all(&dir).unwrap();
        let now = 1_775_000_000u64;
        let fresh = UsageRecord {
            ts: now - 100,
            outcome: "frame".into(),
            frame: Some(1),
            tokens: Some(Tokens {
                prompt: Some(1000),
                completion: Some(500),
                reasoning: Some(200),
                total: Some(1500),
            }),
            cost_usd: Some(0.001),
            error: None,
        };
        let mut old = fresh.clone();
        old.ts = now - DAY_SECS - 10;
        old.outcome = "stood-still".into();
        old.frame = None;
        old.cost_usd = None; // recorded before prices were configured
        let err = UsageRecord::error(now - 50, "timeout");
        for record in [&fresh, &old, &err] {
            append(&dir, record).unwrap();
        }

        let summary = summarize(&dir, now).unwrap();
        assert_eq!(summary.all.calls, 3);
        assert_eq!(summary.all.frames, 1);
        assert_eq!(summary.all.stood_still, 1);
        assert_eq!(summary.all.errors, 1);
        // The stood-still carried the same stub tokens as the frame; errors carry none.
        assert_eq!(summary.all.prompt_tokens, 2000);
        assert_eq!(summary.all.completion_tokens, 1000);
        assert!((summary.all.cost_usd - 0.001).abs() < 1e-12);
        // Only the two fresh lines are inside the 24h window.
        assert_eq!(summary.recent.calls, 2);
        assert_eq!(summary.recent.frames, 1);
        assert_eq!(summary.recent.errors, 1);
        assert_eq!(summary.unreadable, 0);
    }

    #[test]
    fn summarize_skips_unreadable_lines() {
        let temp = TempDir::new("usage-unreadable");
        let dir = temp.path.join("w");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            log_path(&dir),
            "not json\n{\"ts\":1,\"outcome\":\"error\",\"frame\":null,\"tokens\":null,\"cost_usd\":null,\"error\":\"x\"}\n\n",
        )
        .unwrap();
        let summary = summarize(&dir, 10_000).unwrap();
        assert_eq!(summary.unreadable, 1);
        assert_eq!(summary.all.calls, 1);
        assert_eq!(summary.all.errors, 1);
    }

    #[test]
    fn format_summary_with_and_without_cost() {
        let mut summary = Summary::default();
        summary.all = Totals {
            calls: 3,
            frames: 2,
            stood_still: 0,
            errors: 1,
            prompt_tokens: 2000,
            completion_tokens: 1000,
            cost_usd: 0.002,
        };
        summary.recent = summary.all;
        let text = format_summary("forest", &summary);
        assert!(text.contains("[forest] cost report: 3 call(s) logged"));
        assert!(text.contains("all time: 3 call(s) — 2 frame(s), 0 stood still, 1 error(s) — 2000 in / 1000 out — $0.0020"));
        assert!(text.contains("average: $0.0010 per frame"));

        summary.all.cost_usd = 0.0;
        summary.recent.cost_usd = 0.0;
        let text = format_summary("forest", &summary);
        assert!(!text.contains('$'), "no cost recorded: {text}");
        assert!(!text.contains("average"));
    }

    #[test]
    fn usage_line_variants() {
        let u = usage(1016, 917, 3859);
        assert_eq!(
            format_usage_line("forest", Some(&u), Some(0.0006)).unwrap(),
            "[forest] usage: 1016 in / 917 out (3859 reasoning) — $0.0006"
        );
        assert_eq!(
            format_usage_line("forest", Some(&u), None).unwrap(),
            "[forest] usage: 1016 in / 917 out (3859 reasoning)"
        );
        let no_reasoning = Usage {
            prompt_tokens: Some(100),
            completion_tokens: Some(50),
            reasoning_tokens: None,
            total_tokens: Some(150),
        };
        assert_eq!(
            format_usage_line("forest", Some(&no_reasoning), None).unwrap(),
            "[forest] usage: 100 in / 50 out"
        );
        let total_only = Usage {
            prompt_tokens: None,
            completion_tokens: None,
            reasoning_tokens: None,
            total_tokens: Some(42),
        };
        assert_eq!(
            format_usage_line("forest", Some(&total_only), None).unwrap(),
            "[forest] usage: 42 tokens"
        );
        assert_eq!(format_usage_line("forest", None, None), None);
    }
}
