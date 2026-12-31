use super::failure_without_address;
use backbone_email::EmailError;

#[test]
fn a_failed_send_is_named_without_the_servers_words() {
    for (error, logged) in [
        (
            EmailError::SmtpSend(
                "permanent error (550): 5.1.1 <siti@reader.example> unknown".into(),
            ),
            "permanent error (550)",
        ),
        (
            EmailError::SmtpSend("Connection error: refused".into()),
            "Connection error",
        ),
        (
            EmailError::InvalidEmail("Invalid to address: siti@reader".into()),
            "an address is not valid",
        ),
        (
            EmailError::Other("Invalid recipient email address: siti".into()),
            "the email could not be written",
        ),
    ] {
        assert_eq!(failure_without_address(&error), logged);
    }
}
