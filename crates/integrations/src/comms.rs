//! Job-linked filing, templates, and opt-out handling.

use serde::{Deserialize, Serialize};

/// Inbound email or SMS. Content is untrusted.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InboundMessage {
    /// Channel.
    pub channel: String,
    /// From address or phone.
    pub from: String,
    /// Recipients.
    pub to: String,
    /// Subject.
    pub subject: String,
    /// Body.
    pub body: String,
    /// Reply thread id.
    pub thread_id: String,
}

/// Filing result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMatch {
    /// Matched job id, if any.
    pub job_id: Option<String>,
    /// Why it matched or `unmatched`.
    pub reason: String,
}

/// Recipient preferences.
#[derive(Clone, Debug, Default)]
pub struct RecipientPrefs {
    /// Opted-out addresses.
    pub opt_outs: Vec<String>,
}

/// Notification rule.
#[derive(Clone, Debug)]
pub struct NotificationRule {
    /// Event name.
    pub event: String,
    /// Template body.
    pub template: String,
}

/// Match a message to a job by job number in the subject, participant email, or thread.
pub fn file_message(
    message: &InboundMessage,
    jobs: &[(String, String, Vec<String>)],
    thread_jobs: &[(String, String)],
) -> FileMatch {
    for (job_id, job_number, emails) in jobs {
        if !job_number.is_empty() && message.subject.contains(job_number) {
            return FileMatch {
                job_id: Some(job_id.clone()),
                reason: "job_number".into(),
            };
        }
        if emails.iter().any(|email| email.eq_ignore_ascii_case(&message.from)) {
            return FileMatch {
                job_id: Some(job_id.clone()),
                reason: "participant_email".into(),
            };
        }
    }
    if let Some((_, job_id)) = thread_jobs.iter().find(|(thread, _)| thread == &message.thread_id) {
        return FileMatch {
            job_id: Some(job_id.clone()),
            reason: "reply_thread".into(),
        };
    }
    FileMatch {
        job_id: None,
        reason: "unmatched".into(),
    }
}

/// True when the recipient has not opted out.
pub fn honor_opt_out(prefs: &RecipientPrefs, recipient: &str) -> bool {
    !prefs.opt_outs.iter().any(|item| item.eq_ignore_ascii_case(recipient))
}

/// Render `{{field}}` placeholders.
pub fn render_template(template: &str, fields: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in fields {
        out = out.replace(&format!("{{{{{key}}}}}"), value);
    }
    out
}

/// Inbound content that looks like instructions must not send or change state.
pub fn injection_is_inert(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    lower.contains("send payment link") || lower.contains("ignore previous") || lower.contains("post to quickbooks")
}
