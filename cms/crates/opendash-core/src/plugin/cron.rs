use serde::{Deserialize, Serialize};

pub const MAX_CRON_JOBS_PER_PLUGIN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginCronDecl {
    pub id: String,
    pub schedule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub enum CronSchedule {
    EveryMinutes(u32),
    FiveField {
        minutes: Vec<bool>, // 0..60
        hours: Vec<bool>,   // 0..24
    },
}

fn parse_field(field: &str, min: usize, max: usize) -> Result<Vec<bool>, &'static str> {
    let mut allowed = vec![false; max + 1];
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err("Empty cron field segment");
        }
        let (range_str, step) = if let Some((r, s)) = part.split_once('/') {
            let step_val: usize = s.parse().map_err(|_| "Invalid cron step")?;
            if step_val == 0 {
                return Err("Cron step must be > 0");
            }
            (r, step_val)
        } else {
            (part, 1)
        };
        let (start, end) = if range_str == "*" {
            (min, max)
        } else if let Some((a, b)) = range_str.split_once('-') {
            let start_v: usize = a.parse().map_err(|_| "Invalid cron range start")?;
            let end_v: usize = b.parse().map_err(|_| "Invalid cron range end")?;
            if start_v < min || end_v > max || start_v > end_v {
                return Err("Cron range out of bounds");
            }
            (start_v, end_v)
        } else {
            let v: usize = range_str.parse().map_err(|_| "Invalid cron number")?;
            if v < min || v > max {
                return Err("Cron value out of bounds");
            }
            (v, v)
        };
        let mut cur = start;
        while cur <= end {
            allowed[cur] = true;
            cur += step;
        }
    }
    if !allowed.iter().any(|&v| v) {
        return Err("Cron field matches no values");
    }
    Ok(allowed)
}

pub fn parse_cron_schedule(expr: &str) -> Result<CronSchedule, &'static str> {
    let trimmed = expr.trim();
    if trimmed == "@hourly" {
        return parse_cron_schedule("0 * * * *");
    }
    if trimmed == "@daily" {
        return parse_cron_schedule("0 0 * * *");
    }
    if let Some(rest) = trimmed.strip_prefix("@every ") {
        let mins_str = rest
            .trim()
            .strip_suffix('m')
            .ok_or("Expected @every <N>m")?;
        let mins: u32 = mins_str.parse().map_err(|_| "Invalid @every minutes")?;
        if !(1..=1440).contains(&mins) {
            return Err("@every minutes must be 1..=1440");
        }
        return Ok(CronSchedule::EveryMinutes(mins));
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() != 5 {
        return Err("Cron expression must have 5 fields or @hourly/@daily/@every Nm");
    }
    let minutes = parse_field(parts[0], 0, 59)?;
    let hours = parse_field(parts[1], 0, 23)?;
    let _dom = parse_field(parts[2], 1, 31)?;
    let _mon = parse_field(parts[3], 1, 12)?;
    let _dow = parse_field(parts[4], 0, 7)?;
    Ok(CronSchedule::FiveField { minutes, hours })
}

impl CronSchedule {
    pub fn next_run_after_secs(&self, now_secs: i64) -> i64 {
        let base_min = (now_secs / 60) + 1;
        match self {
            CronSchedule::EveryMinutes(n) => (base_min + i64::from(*n) - 1) * 60,
            CronSchedule::FiveField { minutes, hours } => {
                for offset in 0..1440i64 {
                    let candidate_min = base_min + offset;
                    let m = (candidate_min.rem_euclid(60)) as usize;
                    let h = ((candidate_min / 60).rem_euclid(24)) as usize;
                    if minutes[m] && hours[h] {
                        return candidate_min * 60;
                    }
                }
                (base_min + 60) * 60
            }
        }
    }
}

pub fn validate_cron_decls(decls: &[PluginCronDecl]) -> Result<(), &'static str> {
    if decls.len() > MAX_CRON_JOBS_PER_PLUGIN {
        return Err("Plugin exceeds maximum of 8 cron jobs");
    }
    let mut seen = std::collections::BTreeSet::new();
    for decl in decls {
        if !crate::id::valid_snake_key(&decl.id) {
            return Err("Invalid cron job id (must be snake_key)");
        }
        if !seen.insert(decl.id.as_str()) {
            return Err("Duplicate cron job id");
        }
        parse_cron_schedule(&decl.schedule)?;
    }
    Ok(())
}
