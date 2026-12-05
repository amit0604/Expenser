//! Outbound email backends for M8 verification / password reset.
//!
//! Backends must never log token plaintext. Only destination + subject are safe.

#[derive(Debug, Clone)]
pub struct OutboundEmail {
    pub to: String,
    pub subject: String,
    pub body_text: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Mailer {
    #[default]
    Log,
}

impl Mailer {
    pub async fn send(&self, email: OutboundEmail) -> Result<(), crate::error::ApiError> {
        match self {
            Self::Log => {
                tracing::info!(
                    to = %email.to,
                    subject = %email.subject,
                    body_chars = email.body_text.chars().count(),
                    "mail dispatched via LogMailer"
                );
                Ok(())
            }
        }
    }
}
