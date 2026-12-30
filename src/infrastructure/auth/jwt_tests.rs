use super::*;

fn service() -> JwtService {
    JwtService::new(JwtConfig {
        secret: "a-secret-only-this-test-knows".into(),
        issuer: "issuer".into(),
        audience: "audience".into(),
        access_token_ttl_secs: 60,
    })
}

#[test]
fn a_session_token_carries_its_sign_in() -> Result<(), Box<dyn std::error::Error>> {
    let family = Uuid::from_u128(7);
    let (token, _) = service().generate_session_access_token("u", "u@example.org", &[], family)?;
    assert_eq!(service().validate_token(&token)?.sid, Some(family));
    Ok(())
}

#[test]
fn a_token_that_names_no_sign_in_stays_valid_and_has_no_claim(
) -> Result<(), Box<dyn std::error::Error>> {
    let (token, _) = service().generate_access_token("u", "u@example.org", &[])?;
    let claims = service().validate_token(&token)?;
    assert_eq!(claims.sid, None);
    let body = serde_json::to_value(&claims)?;
    assert!(
        body.get("sid").is_none(),
        "an absent sid was written: {body}"
    );
    Ok(())
}

#[test]
fn a_sid_that_is_no_session_family_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let (token, _) = service().generate_access_token("u", "u@example.org", &[])?;
    let mut claims = serde_json::to_value(service().validate_token(&token)?)?;
    claims
        .as_object_mut()
        .ok_or("claims are an object")?
        .insert("sid".into(), "not-a-uuid".into());
    let key = EncodingKey::from_secret(b"a-secret-only-this-test-knows");
    let forged = encode(&Header::default(), &claims, &key)?;
    assert!(service().validate_token(&forged).is_err());
    Ok(())
}
