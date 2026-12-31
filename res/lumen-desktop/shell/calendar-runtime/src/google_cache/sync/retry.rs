use super::{Duration, FetchError, Instant, Value};

// The parent stops the provider at 100s. Reserve 15s for cache writes
// and exit, and stop scheduling retries 15s before the read deadline.
pub(crate) fn retry_reads(
    remote: bool,
    start: Instant,
    mut sleep: impl FnMut(Duration),
    mut fetch: impl FnMut(&str, Option<Instant>) -> Result<Value, FetchError>,
) -> impl FnMut(&str) -> Result<Value, FetchError> {
    let read_deadline = start + Duration::from_secs(85);
    let retry_cutoff = start + Duration::from_secs(70);
    move |uid| {
        if !remote {
            return fetch(uid, None);
        }
        if Instant::now() >= read_deadline {
            return Err(FetchError::Temporary);
        }
        let mut result = fetch(uid, Some(read_deadline));
        for delay in [Duration::from_millis(250), Duration::from_secs(1)] {
            if !matches!(result, Err(FetchError::Temporary))
                || Instant::now() + delay >= retry_cutoff
            {
                break;
            }
            sleep(delay);
            let now = Instant::now();
            if now >= retry_cutoff {
                break;
            }
            result = fetch(uid, Some(read_deadline.min(now + Duration::from_secs(15))));
        }
        result
    }
}
