//! iCalendar export and import adapter.

use crate::DocError;

/// One calendar event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalEvent {
    /// UID.
    pub uid: String,
    /// Summary.
    pub summary: String,
    /// Start date `YYYY-MM-DD`.
    pub start: String,
    /// End date `YYYY-MM-DD`.
    pub end: String,
}

/// Write a VCALENDAR document.
pub fn export_ics(events: &[CalEvent]) -> String {
    let mut out =
        String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//contractor-app//EN\r\nCALSCALE:GREGORIAN\r\n");
    let mut ordered = events.to_vec();
    ordered.sort_by(|a, b| a.uid.cmp(&b.uid));
    for event in ordered {
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}\r\n", event.uid));
        out.push_str(&format!("SUMMARY:{}\r\n", escape(&event.summary)));
        out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", event.start.replace('-', "")));
        out.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", event.end.replace('-', "")));
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Parse VEVENT rows from an `.ics` document.
pub fn import_ics(text: &str) -> Result<Vec<CalEvent>, DocError> {
    let mut events = Vec::new();
    let mut uid = String::new();
    let mut summary = String::new();
    let mut start = String::new();
    let mut end = String::new();
    let mut in_event = false;
    for raw in text.replace("\r\n", "\n").lines() {
        let line = raw.trim();
        if line == "BEGIN:VEVENT" {
            in_event = true;
            uid.clear();
            summary.clear();
            start.clear();
            end.clear();
        } else if line == "END:VEVENT" && in_event {
            events.push(CalEvent {
                uid: uid.clone(),
                summary: summary.clone(),
                start: dash_date(&start),
                end: dash_date(&end),
            });
            in_event = false;
        } else if in_event {
            if let Some(value) = line.strip_prefix("UID:") {
                uid = value.to_string();
            } else if let Some(value) = line.strip_prefix("SUMMARY:") {
                summary = unescape(value);
            } else if let Some(value) = line.strip_prefix("DTSTART;VALUE=DATE:") {
                start = value.to_string();
            } else if let Some(value) = line.strip_prefix("DTSTART:") {
                start = value.chars().take(8).collect();
            } else if let Some(value) = line.strip_prefix("DTEND;VALUE=DATE:") {
                end = value.to_string();
            } else if let Some(value) = line.strip_prefix("DTEND:") {
                end = value.chars().take(8).collect();
            }
        }
    }
    events.sort_by(|a, b| a.uid.cmp(&b.uid));
    Ok(events)
}

fn dash_date(compact: &str) -> String {
    if compact.len() >= 8 {
        format!("{}-{}-{}", &compact[0..4], &compact[4..6], &compact[6..8])
    } else {
        compact.to_string()
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    text.replace("\\n", "\n")
        .replace("\\;", ";")
        .replace("\\,", ",")
        .replace("\\\\", "\\")
}
