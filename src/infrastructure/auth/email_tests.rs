use super::{failure_without_address, html_to_text};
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

#[test]
fn the_text_part_keeps_what_the_tags_enclose() {
    let html = r#"<div style="margin:0"><h2>Reset Your Password</h2><p>Your code is:</p><p style="font-size:32px">482913</p><p>It expires in <strong>15 minutes</strong>.</p><p style="color:#888">If you didn't ask &amp; don't know why, ignore it.</p></div>"#;
    assert_eq!(
        html_to_text(html),
        "Reset Your Password\nYour code is:\n482913\nIt expires in 15 minutes.\nIf you didn't ask & don't know why, ignore it."
    );
}

#[test]
fn text_that_looks_like_a_tag_only_after_decoding_stays() {
    assert_eq!(html_to_text("<p>Toko &lt;Melati&gt;</p>"), "Toko <Melati>");
}
