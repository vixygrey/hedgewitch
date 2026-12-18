//! Slow roots (#22): CI jobs far slower than the other jobs of their workflow, judged by
//! their median durations over recent successful runs of the default branch (decisions/slow-roots.md).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::gh::{self, Gh};
use crate::grounds::SlowRoots;
use crate::report::Finding;

/// One workflow's recent successful runs, each as its jobs' durations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    /// The workflow file, such as `.github/workflows/ci.yml`.
    pub path: String,
    /// One entry per run, newest first, mapping each job that succeeded to its seconds.
    pub runs: Vec<BTreeMap<String, u64>>,
}

/// Reads the latest successful runs on `branch` of each active workflow of `owner/repo`.
pub fn read(
    gh: &Gh,
    owner: &str,
    repo: &str,
    branch: &str,
    settings: &SlowRoots,
) -> Result<Vec<Workflow>, gh::Error> {
    let base = format!("repos/{owner}/{repo}/actions");
    #[derive(Deserialize)]
    struct Workflows {
        workflows: Vec<WorkflowEntry>,
    }
    #[derive(Deserialize)]
    struct WorkflowEntry {
        id: u64,
        path: String,
        state: String,
    }
    #[derive(Deserialize)]
    struct Runs {
        workflow_runs: Vec<RunEntry>,
    }
    #[derive(Deserialize)]
    struct RunEntry {
        id: u64,
    }
    let workflows: Workflows = get(gh, &format!("{base}/workflows?per_page=100"))?;
    let mut read = Vec::new();
    for workflow in workflows.workflows {
        if workflow.state != "active" {
            continue;
        }
        let runs: Runs = get(
            gh,
            &format!(
                "{base}/workflows/{}/runs?branch={}&status=success&per_page={}",
                workflow.id,
                encode(branch),
                settings.runs
            ),
        )?;
        let mut timed = Vec::new();
        // Each run's jobs take one request, and each request about half a second, so they
        // are read a few at a time.
        for batch in runs.workflow_runs.chunks(CONCURRENT_REQUESTS) {
            let answers: Vec<Result<BTreeMap<String, u64>, gh::Error>> =
                std::thread::scope(|scope| {
                    let readers: Vec<_> = batch
                        .iter()
                        .map(|run| scope.spawn(|| run_durations(gh, &base, run.id)))
                        .collect();
                    readers
                        .into_iter()
                        .map(|reader| match reader.join() {
                            Ok(answer) => answer,
                            // A reader only panics on a bug here; carry its panic on.
                            Err(panic) => std::panic::resume_unwind(panic),
                        })
                        .collect()
                });
            for answer in answers {
                timed.push(answer?);
            }
        }
        read.push(Workflow {
            path: workflow.path,
            runs: timed,
        });
    }
    Ok(read)
}

/// How many requests for runs' jobs are made at once: enough to hide most of each
/// request's wait, and far below GitHub's limit of 100 concurrent requests.
const CONCURRENT_REQUESTS: usize = 8;

/// The durations of the successful jobs of run `id`.
fn run_durations(gh: &Gh, base: &str, id: u64) -> Result<BTreeMap<String, u64>, gh::Error> {
    let endpoint = format!("{base}/runs/{id}/jobs?per_page=100");
    let jobs: Jobs = get(gh, &endpoint)?;
    durations(&jobs).map_err(|detail| gh::Error::Failed {
        request: format!("gh api {endpoint}"),
        detail,
    })
}

#[derive(Deserialize)]
struct Jobs {
    jobs: Vec<Job>,
}

#[derive(Deserialize)]
struct Job {
    name: String,
    conclusion: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
}

/// Each successful job's duration in seconds.
fn durations(jobs: &Jobs) -> Result<BTreeMap<String, u64>, String> {
    let mut found = BTreeMap::new();
    for job in &jobs.jobs {
        if job.conclusion.as_deref() != Some("success") {
            continue;
        }
        let (Some(start), Some(end)) = (&job.started_at, &job.completed_at) else {
            return Err(format!(
                "job `{}` succeeded without start and end times",
                job.name
            ));
        };
        let (Some(start), Some(end)) = (epoch_seconds(start), epoch_seconds(end)) else {
            return Err(format!(
                "job `{}` has times that aren't YYYY-MM-DDTHH:MM:SSZ: {start}, {end}",
                job.name
            ));
        };
        let seconds = u64::try_from(end - start)
            .map_err(|_| format!("job `{}` ends before it starts", job.name))?;
        found.insert(job.name.clone(), seconds);
    }
    Ok(found)
}

/// Seconds since 1970 for a UTC time as GitHub writes it, `2026-12-14T21:40:02Z`.
fn epoch_seconds(time: &str) -> Option<i64> {
    let bytes = time.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = time.get(range)?;
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    // A second of 60 is a leap second.
    if !(1..=month_days).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // Days from 1970-01-01 to the date, by Howard Hinnant's days_from_civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Percent-encodes `text` for a URL's query string.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn get<T: for<'de> Deserialize<'de>>(gh: &Gh, endpoint: &str) -> Result<T, gh::Error> {
    let text = gh.api(&[endpoint])?;
    serde_json::from_str(&text).map_err(|error| gh::Error::Failed {
        request: format!("gh api {endpoint}"),
        detail: format!("GitHub's answer wasn't the expected shape: {error}"),
    })
}

/// The slow roots among `workflows`, and a note naming the workflows with too few runs
/// on `branch` to judge.
pub fn judge(
    workflows: &[Workflow],
    settings: &SlowRoots,
    branch: &str,
) -> (Vec<Finding>, Vec<String>) {
    let needed = settings.needed as usize;
    let mut findings = Vec::new();
    let mut too_few = Vec::new();
    for workflow in workflows {
        if workflow.runs.len() < needed {
            too_few.push(format!("{} ({})", workflow.path, workflow.runs.len()));
            continue;
        }
        let mut times: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
        for run in &workflow.runs {
            for (job, seconds) in run {
                times.entry(job).or_default().push(*seconds);
            }
        }
        let medians: Vec<(&str, u64, usize)> = times
            .into_iter()
            .filter(|(_, seconds)| seconds.len() >= needed)
            .map(|(job, mut seconds)| (job, median(&mut seconds), seconds.len()))
            .collect();
        for (i, &(job, job_median, runs)) in medians.iter().enumerate() {
            let mut siblings: Vec<u64> = medians
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, &(_, m, _))| m)
                .collect();
            if siblings.is_empty() {
                continue;
            }
            let siblings_median = median(&mut siblings);
            if job_median >= settings.floor_seconds
                && job_median as f64 >= settings.ratio * siblings_median as f64
            {
                findings.push(Finding::SlowRoot {
                    workflow: workflow.path.clone(),
                    job: job.to_string(),
                    median_seconds: job_median,
                    siblings_median_seconds: siblings_median,
                    runs,
                });
            }
        }
    }
    let mut notes = Vec::new();
    if !too_few.is_empty() {
        notes.push(format!(
            "Slow roots: not judged, with fewer than the {needed} successful runs on {branch} \
             needed: {}.",
            too_few.join(", ")
        ));
    }
    (findings, notes)
}

/// The median of `values`, which must not be empty: the mean of the middle two, rounded
/// down, when there is an even number.
fn median(values: &mut [u64]) -> u64 {
    values.sort_unstable();
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        // The mean of two u64s without overflow.
        let (a, b) = (values[middle - 1], values[middle]);
        a / 2 + b / 2 + (a % 2 + b % 2) / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workflow whose `runs` runs each took `jobs`.
    fn workflow(path: &str, jobs: &[(&str, u64)], runs: usize) -> Workflow {
        let run: BTreeMap<String, u64> = jobs.iter().map(|(j, s)| ((*j).to_string(), *s)).collect();
        Workflow {
            path: path.into(),
            runs: vec![run; runs],
        }
    }

    fn ci(test_seconds: u64, runs: usize) -> Workflow {
        workflow(
            ".github/workflows/ci.yml",
            &[
                ("lint", 60),
                ("build", 120),
                ("docs", 90),
                ("test", test_seconds),
            ],
            runs,
        )
    }

    #[test]
    fn a_job_three_times_its_siblings_and_over_the_floor_is_slow() {
        let (findings, notes) = judge(&[ci(400, 5)], &SlowRoots::default(), "main");
        assert_eq!(
            findings,
            [Finding::SlowRoot {
                workflow: ".github/workflows/ci.yml".into(),
                job: "test".into(),
                median_seconds: 400,
                siblings_median_seconds: 90,
                runs: 5,
            }]
        );
        assert_eq!(notes, Vec::<String>::new());
    }

    #[test]
    fn a_job_under_the_ratio_or_the_floor_is_not_slow() {
        assert_eq!(judge(&[ci(260, 10)], &SlowRoots::default(), "main").0, []);
        let quick = workflow(
            ".github/workflows/ci.yml",
            &[("lint", 10), ("fmt", 10), ("test", 100)],
            5,
        );
        assert_eq!(
            judge(std::slice::from_ref(&quick), &SlowRoots::default(), "main").0,
            [],
            "100 s is under the 120 s floor"
        );
        let no_floor = SlowRoots {
            floor_seconds: 0,
            ..SlowRoots::default()
        };
        assert_eq!(judge(&[quick], &no_floor, "main").0.len(), 1);
    }

    #[test]
    fn medians_ignore_one_slow_run() {
        let mut slow_once = ci(100, 5);
        slow_once.runs[0].insert("test".into(), 3_000);
        assert_eq!(judge(&[slow_once], &SlowRoots::default(), "main").0, []);
    }

    #[test]
    fn a_workflow_with_too_few_runs_is_noted_not_judged() {
        let (findings, notes) = judge(&[ci(1_000, 4)], &SlowRoots::default(), "trunk");
        assert_eq!(findings, []);
        assert_eq!(
            notes,
            [
                "Slow roots: not judged, with fewer than the 5 successful runs on trunk needed: \
              .github/workflows/ci.yml (4)."
            ]
        );
        let mut never = ci(1_000, 0);
        never.path = ".github/workflows/release.yml".into();
        let (findings, notes) = judge(
            &[ci(400, 5), ci(1_000, 1), never],
            &SlowRoots::default(),
            "main",
        );
        assert_eq!(
            findings.len(),
            1,
            "the workflow with enough runs is still judged"
        );
        assert_eq!(
            notes,
            [
                "Slow roots: not judged, with fewer than the 5 successful runs on main needed: \
              .github/workflows/ci.yml (1), .github/workflows/release.yml (0)."
            ],
            "one note covers every workflow skipped"
        );
    }

    #[test]
    fn a_workflow_with_one_job_is_never_judged() {
        let release = workflow(".github/workflows/release.yml", &[("build", 3_600)], 5);
        assert_eq!(
            judge(&[release], &SlowRoots::default(), "main"),
            (vec![], vec![])
        );
    }

    #[test]
    fn a_job_with_too_few_successes_is_neither_judged_nor_a_sibling() {
        let mut ci = workflow(
            ".github/workflows/ci.yml",
            &[("lint", 60), ("test", 400)],
            5,
        );
        ci.runs[0].insert("deploy".into(), 10_000);
        let (findings, _) = judge(&[ci], &SlowRoots::default(), "main");
        let jobs: Vec<&str> = findings
            .iter()
            .map(|f| match f {
                Finding::SlowRoot { job, .. } => job.as_str(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(jobs, ["test"], "deploy ran once, so it isn't judged");
    }

    #[test]
    fn medians_of_even_counts_take_the_middle_two() {
        assert_eq!(median(&mut [4, 1, 3, 2]), 2);
        assert_eq!(median(&mut [3, 1, 2]), 2);
        assert_eq!(median(&mut [u64::MAX, u64::MAX]), u64::MAX);
    }

    #[test]
    fn github_times_are_read_as_utc_seconds() {
        assert_eq!(epoch_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(epoch_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert!(
            epoch_seconds("2028-02-29T00:00:00Z").is_some(),
            "2028 is a leap year"
        );
        assert_eq!(epoch_seconds("2026-12-14T21:40:02Z"), Some(1_797_284_402));
        for bad in [
            "2026-12-14 21:40:02Z",
            "2026-12-14T21:40:02",
            "2026-13-14T21:40:02Z",
            "2026-12-14T21:40:02+01:00",
            "2026-1a-14T21:40:02Z",
            "2026-02-29T00:00:00Z",
        ] {
            assert_eq!(epoch_seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_successful_jobs_are_timed() {
        let jobs: Jobs = serde_json::from_str(
            r#"{"jobs":[
                {"name":"test","conclusion":"success","started_at":"2026-12-14T21:00:00Z","completed_at":"2026-12-14T21:02:30Z"},
                {"name":"skip","conclusion":"skipped","started_at":"2026-12-14T21:00:00Z","completed_at":"2026-12-14T21:00:00Z"},
                {"name":"running","conclusion":null,"started_at":"2026-12-14T21:00:00Z","completed_at":null}
            ]}"#,
        )
        .unwrap();
        assert_eq!(
            durations(&jobs).unwrap(),
            BTreeMap::from([("test".to_string(), 150)])
        );
        let backwards: Jobs = serde_json::from_str(
            r#"{"jobs":[{"name":"odd","conclusion":"success","started_at":"2026-12-14T21:00:00Z","completed_at":"2026-12-14T20:00:00Z"}]}"#,
        )
        .unwrap();
        assert!(
            durations(&backwards)
                .unwrap_err()
                .contains("ends before it starts")
        );
    }

    #[test]
    fn branches_are_encoded_for_the_query_string() {
        assert_eq!(encode("main"), "main");
        assert_eq!(encode("release/1.0 & more"), "release%2F1.0%20%26%20more");
    }

    #[test]
    fn workflows_are_read_through_gh() {
        use crate::gh::tests::{fake_gh, temp_dir};
        let dir = temp_dir("slow-roots-read");
        // The fake answers every request alike, so one answer holds all three shapes.
        let answer = r#"{
            "workflows":[
                {"id":1,"path":".github/workflows/ci.yml","state":"active"},
                {"id":2,"path":".github/workflows/old.yml","state":"disabled_manually"}
            ],
            "workflow_runs":[{"id":1},{"id":2},{"id":3},{"id":4},{"id":5},{"id":6},{"id":7},{"id":8},{"id":9}],
            "jobs":[{"name":"test","conclusion":"success","started_at":"2026-12-14T21:00:00Z","completed_at":"2026-12-14T21:01:00Z"}]
        }"#;
        let gh = Gh::new(fake_gh(&dir, answer, "", 0).to_string_lossy());
        let read = read(&gh, "o", "r", "main", &SlowRoots::default()).unwrap();
        assert_eq!(
            read,
            [Workflow {
                path: ".github/workflows/ci.yml".into(),
                runs: vec![BTreeMap::from([("test".to_string(), 60)]); 9],
            }]
        );
        let forbidden = Gh::new(
            fake_gh(&dir, "", "gh: Resource not accessible (HTTP 403)", 1).to_string_lossy(),
        );
        assert!(matches!(
            super::read(&forbidden, "o", "r", "main", &SlowRoots::default()),
            Err(gh::Error::Forbidden { .. })
        ));
    }
}
