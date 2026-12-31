use super::*;
use std::time::{Duration, UNIX_EPOCH};

mod history;
mod metadata;
mod moves;
mod recovery;
fn wait(jobs: &Arc<Jobs>, id: &str) -> Value {
    for _ in 0..1000 {
        if let Some(job) = jobs.state()["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|job| job["id"] == id)
        {
            if !["running", "cancelling"].contains(&job["state"].as_str().unwrap_or("")) {
                return job.clone();
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("File job did not finish");
}

fn run(
    jobs: &Arc<Jobs>,
    operation: &str,
    paths: &[&Path],
    destination: &Path,
    conflict: &str,
) -> Value {
    let request = json!({"operation":operation,
            "paths":paths.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>(),
        "destination":destination,"conflict":conflict});
    let id = jobs.start(request).unwrap()["job"]
        .as_str()
        .unwrap()
        .to_owned();
    wait(jobs, &id)
}
