pub(super) const RAW: &str = "BEGIN:VEVENT\n\
                              UID:fixture\n\
                              DTSTART:20261008T080000Z\n\
                              DTEND:20261008T090000Z\n\
                              SUMMARY:Appointment\n\
                              X-EVOLUTION-CALDAV-ETAG:version-one\n\
                              END:VEVENT\n";

pub(super) const SERIES: &str = "BEGIN:VEVENT\n\
                                 UID:fixture\n\
                                 DTSTART:20261001T080000Z\n\
                                 DTEND:20261001T090000Z\n\
                                 RRULE:FREQ=WEEKLY;COUNT=3\n\
                                 SUMMARY:Master\n\
                                 X-EVOLUTION-CALDAV-ETAG:version-one\n\
                                 END:VEVENT\n";
