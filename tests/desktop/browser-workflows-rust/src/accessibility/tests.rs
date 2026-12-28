use super::*;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
fn clock(values: Vec<f64>) -> impl FnMut() -> f64 {
    let mut values = VecDeque::from(values);
    move || values.pop_front().unwrap_or(0.0)
}
#[test]
fn remaining_budget_bounds_last_roundtrip() {
    let seen = Rc::new(Cell::new(0.0));
    let copy = seen.clone();
    let value = bounded_call(&mut clock(vec![4.8, 4.9]), Some(5.0), |timeout| {
        copy.set(timeout.as_secs_f64());
        Ok("row")
    })
    .unwrap();
    assert_eq!(value, "row");
    assert!((seen.get() - 0.2).abs() < 1e-9);
}
#[test]
fn late_response_never_succeeds() {
    let value = bounded_call(&mut clock(vec![4.8, 5.01]), Some(5.0), |_| Ok("late"));
    assert!(value.unwrap_err().to_string().contains("budget"));
}
#[test]
fn expired_budget_skips_provider() {
    let called = Cell::new(false);
    let value = bounded_call(&mut clock(vec![5.0]), Some(5.0), |_| {
        called.set(true);
        Ok(())
    });
    assert!(value.is_err());
    assert!(!called.get());
}
#[test]
fn individual_cap_is_half_second() {
    let seen = Cell::new(0.0);
    bounded_call(&mut clock(vec![1.0, 1.2]), Some(5.0), |timeout| {
        seen.set(timeout.as_secs_f64());
        Ok(())
    })
    .unwrap();
    assert_eq!(seen.get(), 0.5);
}
struct Fake {
    names: Vec<String>,
    pid_error: bool,
    describe_error: bool,
    pid_calls: usize,
    list_timeout: f64,
}
impl Provider for Fake {
    fn list_names(&mut self, timeout: Duration) -> Result<Vec<String>> {
        self.list_timeout = timeout.as_secs_f64();
        Ok(self.names.clone())
    }
    fn pid(&mut self, _: &str, _: Duration) -> Result<u32> {
        self.pid_calls += 1;
        if self.pid_error {
            Err(fail("late"))
        } else {
            Ok(123)
        }
    }
    fn describe(&mut self, _: &(String, String), _: Duration) -> Result<Value> {
        if self.describe_error {
            Err(fail("unavailable"))
        } else {
            Ok(json!({"reference":["owner","/path"],"name":"root","role":"frame"}))
        }
    }
    fn children(&mut self, _: &(String, String), _: Duration) -> Result<Vec<(String, String)>> {
        Ok(Vec::new())
    }
}
fn fake(names: Vec<String>) -> Fake {
    Fake {
        names,
        pid_error: false,
        describe_error: false,
        pid_calls: 0,
        list_timeout: 0.0,
    }
}
#[test]
fn owner_list_roundtrip_is_bounded() {
    let mut observer = Observer {
        provider: fake(Vec::new()),
        clock: clock(vec![0.0, 0.0, 0.1]),
    };
    assert!(observer.diagnostics().unwrap().is_empty());
    assert_eq!(observer.provider.list_timeout, 0.5);
}
#[test]
fn oversized_owner_list_rejected_before_pid() {
    let mut observer = Observer {
        provider: fake((0..257).map(|i| format!(":1.{i}")).collect()),
        clock: clock(vec![0.0, 0.0, 0.1]),
    };
    assert!(
        observer
            .diagnostics()
            .unwrap_err()
            .to_string()
            .contains("count budget")
    );
    assert_eq!(observer.provider.pid_calls, 0);
}
#[test]
fn late_owner_error_does_not_escape_budget() {
    let mut provider = fake(vec![":1.2".into()]);
    provider.pid_error = true;
    let mut observer = Observer {
        provider,
        clock: clock(vec![0.0, 0.0, 0.1, 0.1, 5.01]),
    };
    assert!(
        observer
            .diagnostics()
            .unwrap_err()
            .to_string()
            .contains("budget")
    );
    assert_eq!(observer.provider.pid_calls, 1);
}
#[test]
fn unavailable_last_row_cannot_return_after_deadline() {
    let mut provider = fake(Vec::new());
    provider.describe_error = true;
    let mut observer = Observer {
        provider,
        clock: clock(vec![0.0, 0.0, 0.0, 5.01]),
    };
    assert!(
        observer
            .snapshot()
            .unwrap_err()
            .to_string()
            .contains("budget")
    );
}
