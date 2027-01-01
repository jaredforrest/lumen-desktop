use super::{Command, Duration, Instant, Phase, Shared};
use tokio::time::sleep;

pub(super) fn current_phase(b: &super::Broker, now: Instant) -> Result<Phase, &'static str> {
    let mut gate = b.state()?;
    if gate.phase == Phase::Pending && now >= gate.deadline {
        gate.phase = Phase::Expired;
    }
    Ok(gate.phase)
}

pub(super) async fn supervise(b: Shared) -> Result<(), &'static str> {
    loop {
        sleep(Duration::from_millis(150)).await;
        let phase = current_phase(&b, Instant::now())?;
        if phase == Phase::Pending {
            continue;
        }
        eprintln!("{} {phase:?}", b.policy.unit);
        if phase == Phase::Running {
            let result = Command::new("systemctl")
                .args(["--no-ask-password", "start", &b.policy.unit])
                .status()
                .await;
            let outcome = if result.is_ok_and(|s| s.success()) {
                Phase::Completed
            } else {
                Phase::Failed
            };
            b.state()?.phase = outcome;
            eprintln!("{} {outcome:?}", b.policy.unit);
        }
        sleep(Duration::from_secs(30)).await;
        return Ok(());
    }
}
