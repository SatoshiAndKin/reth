//! Engine API JWT handling with the Sonic codec.

use crate::{Claims, JwtError, JwtSecret};
use jsonwebtoken::{
    errors::{Error, ErrorKind},
    Algorithm, DecodingKey, EncodingKey, Header, Validation,
};

const ALGORITHM: Algorithm = Algorithm::HS256;

pub(super) fn encode(secret: &JwtSecret, claims: &Claims) -> Result<String, Error> {
    jsonwebtoken::encode(
        &Header::new(ALGORITHM),
        claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
}

pub(super) fn validate(secret: &JwtSecret, jwt: &str) -> Result<(), JwtError> {
    // Use the same Engine API policy as Alloy's JwtSecret::validate. Its Claims methods own the
    // issuance window and the expiration grace period.
    let mut validation = Validation::new(ALGORITHM);
    validation.required_spec_claims.clear();
    validation.validate_exp = false;

    let token = jsonwebtoken::decode::<Claims>(
        jwt,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|err| match err.kind() {
        ErrorKind::InvalidSignature => JwtError::InvalidSignature,
        ErrorKind::InvalidAlgorithm => JwtError::UnsupportedSignatureAlgorithm,
        _ => JwtError::JwtDecodingError(err.to_string()),
    })?;

    if !token.claims.is_within_time_window() {
        return Err(JwtError::InvalidIssuanceTimestamp);
    }
    if !token.claims.is_exp_valid() {
        return Err(JwtError::JwtDecodingError("exp claim has expired".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_interoperate_with_alloy() {
        let secret = JwtSecret::random();
        let claims = Claims::default();
        assert!(secret.validate(&encode(&secret, &claims).unwrap()).is_ok());
        assert!(validate(&secret, &secret.encode(&claims).unwrap()).is_ok());
    }

    #[test]
    fn rejects_invalid_signatures_algorithms_and_claims() {
        let secret = JwtSecret::random();
        let valid = Claims::default();
        let other = JwtSecret::random();
        let wrong_signature = encode(&other, &valid).unwrap();
        assert!(matches!(validate(&secret, &wrong_signature), Err(JwtError::InvalidSignature)));

        let wrong_algorithm = jsonwebtoken::encode(
            &Header::new(Algorithm::HS384),
            &valid,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap();
        assert!(matches!(
            validate(&secret, &wrong_algorithm),
            Err(JwtError::UnsupportedSignatureAlgorithm)
        ));

        let stale = encode(&secret, &Claims { iat: valid.iat - 120, exp: None }).unwrap();
        assert!(matches!(validate(&secret, &stale), Err(JwtError::InvalidIssuanceTimestamp)));

        let expired = encode(&secret, &Claims { exp: Some(valid.iat - 120), ..valid }).unwrap();
        assert!(matches!(
            validate(&secret, &expired),
            Err(JwtError::JwtDecodingError(message)) if message == "exp claim has expired"
        ));
    }
}
