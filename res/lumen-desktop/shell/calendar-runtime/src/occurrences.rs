use super::{
    BTreeSet, DatePerhapsTime, DateTime, Duration, NaiveDate, NaiveTime, Tz, end_for, local,
    localize,
};
pub(super) struct Expansion {
    pub(super) starts: Vec<DateTime<Tz>>,
    pub(super) all_day: bool,
    span: Duration,
    span_days: i64,
}
impl Expansion {
    pub(super) fn end(&self, start: DateTime<Tz>) -> DateTime<Tz> {
        let tz = start.timezone();
        let Self {
            all_day,
            span,
            span_days,
            ..
        } = *self;
        if all_day {
            localize(
                tz,
                (start.date_naive() + Duration::days(span_days)).and_time(NaiveTime::MIN),
            )
            .unwrap_or(start + span)
        } else {
            start + span
        }
    }
}

pub(super) fn expand(
    view: &icalendar::CalendarEvent<'_>,
    start_value: DatePerhapsTime,
    range: super::MonthRange,
    limit: usize,
) -> Option<Expansion> {
    let super::MonthRange { lo, hi } = range;
    let tz = lo.timezone();
    let event = view.event();
    let all_day = matches!(start_value, DatePerhapsTime::Date(_));
    let base_start = local(start_value, tz)?;
    let base_end = end_for(event, base_start, all_day, tz);
    let span = base_end.signed_duration_since(base_start);
    let span_days = base_end
        .date_naive()
        .signed_duration_since(base_start.date_naive())
        .num_days()
        .max(1);
    let set = view.get_recurrence().ok()?;
    let threshold =
        (lo - span - Duration::seconds(1)).with_timezone(&set.get_dt_start().timezone());
    let upper = hi.with_timezone(&set.get_dt_start().timezone());
    let results = set.after(threshold).before(upper).all((limit + 1) as u16);

    Some(Expansion {
        starts: results
            .dates
            .into_iter()
            .map(|date| date.with_timezone(&tz))
            .collect(),
        all_day,
        span,
        span_days,
    })
}

pub(super) fn mark(
    marks: &mut BTreeSet<String>,
    month: NaiveDate,
    month_end: NaiveDate,
    start: DateTime<Tz>,
    end: DateTime<Tz>,
) {
    let mut first = month.max(start.date_naive());
    let last = (month_end - Duration::days(1)).min((end - Duration::microseconds(1)).date_naive());
    while first <= last {
        marks.insert(first.to_string());
        first += Duration::days(1);
    }
}
