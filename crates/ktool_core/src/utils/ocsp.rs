//! Pure-Rust RFC 6960 OCSP revocation checker for Apple signing certificates.
//! Zero external binaries (no `openssl` CLI dependency).

use apple_codesign::KnownCertificate;
use sha1::{Digest, Sha1};

use crate::CertificateIdentity;

/// Live OCSP revocation status returned by Apple's responder (e.g. `ocsp.apple.com`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevocationStatus {
    Good,
    Revoked {
        reason: Option<String>,
        revoked_at: Option<String>,
    },
    Unknown(String),
}

impl RevocationStatus {
    pub fn is_revoked(&self) -> bool {
        matches!(self, Self::Revoked { .. })
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Revoked { .. } => "revoked",
            Self::Unknown(_) => "unknown",
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            Self::Good => None,
            Self::Revoked { reason, revoked_at } => match (reason.as_deref(), revoked_at.as_deref())
            {
                (Some(r), Some(t)) => Some(format!("{r} · {t}")),
                (Some(r), None) => Some(r.to_string()),
                (None, Some(t)) => Some(t.to_string()),
                (None, None) => Some("Revoked by Apple".to_string()),
            },
            Self::Unknown(msg) => Some(msg.clone()),
        }
    }
}

/// Checks the signing leaf certificate's revocation status against its AIA OCSP responder.
/// Gracefully returns `RevocationStatus::Unknown` if offline or if no issuer/URI is available.
/// Prepares the OCSP request synchronously so the returned future is `Send + 'static` even
/// though `CertificateIdentity` contains a non-`Sync` `PrivateKey` trait object.
pub fn check_revocation(
    identity: &CertificateIdentity,
) -> impl std::future::Future<Output = RevocationStatus> + Send + 'static {
    let prepared: Result<(String, Vec<u8>), String> = (|| {
        let leaf = identity
            .cert
            .as_ref()
            .ok_or_else(|| "Missing signing certificate".to_string())?;
        let leaf_der = leaf
            .encode_der()
            .map_err(|_| "Could not encode certificate DER".to_string())?;
        let uri = extract_ocsp_uri(&leaf_der)
            .ok_or_else(|| "No OCSP URL in certificate".to_string())?;
        let issuer_der = find_issuer_der(leaf, &identity.extra_certs)
            .ok_or_else(|| "Matching Apple issuer CA not found".to_string())?;
        let req_der = build_ocsp_request(&leaf_der, &issuer_der)
            .ok_or_else(|| "Could not build OCSP request".to_string())?;
        Ok((uri, req_der))
    })();

    async move {
        let (uri, req_der) = match prepared {
            Ok(pair) => pair,
            Err(msg) => return RevocationStatus::Unknown(msg),
        };

        let client = match reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .build()
        {
            Ok(c) => c,
            Err(e) => return RevocationStatus::Unknown(format!("HTTP client error: {e}")),
        };

        let resp = match client
            .post(&uri)
            .header("Content-Type", "application/ocsp-request")
            .header("Accept", "application/ocsp-response")
            .body(req_der)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return RevocationStatus::Unknown(format!("OCSP unreachable: {e}")),
        };

        if !resp.status().is_success() {
            return RevocationStatus::Unknown(format!("OCSP HTTP {}", resp.status()));
        }

        match resp.bytes().await {
            Ok(bytes) => parse_ocsp_response(&bytes),
            Err(e) => RevocationStatus::Unknown(format!("OCSP read failed: {e}")),
        }
    }
}

fn find_issuer_der(
    leaf: &x509_certificate::CapturedX509Certificate,
    extra_certs: &[x509_certificate::CapturedX509Certificate],
) -> Option<Vec<u8>> {
    let issuer_name = leaf.issuer_name();
    for cand in extra_certs.iter().chain(KnownCertificate::all().iter().copied()) {
        if cand.subject_name() == issuer_name {
            if let Ok(der) = cand.encode_der() {
                return Some(der);
            }
        }
    }
    None
}

// --- Minimal DER reader / encoder (RFC 6960 SHA-1 CertID) ---

fn read_tlv(data: &[u8]) -> Option<(u8, &[u8], &[u8], &[u8])> {
    let &tag = data.first()?;
    let &first_len = data.get(1)?;
    let (content_len, header_len) = if first_len < 0x80 {
        (first_len as usize, 2usize)
    } else {
        let count = (first_len & 0x7f) as usize;
        if count == 0 || count > 4 {
            return None;
        }
        let len_bytes = data.get(2..2 + count)?;
        let mut val = 0usize;
        for &b in len_bytes {
            val = (val << 8) | (b as usize);
        }
        (val, 2 + count)
    };
    let end = header_len.checked_add(content_len)?;
    let full = data.get(..end)?;
    let value = data.get(header_len..end)?;
    let rest = data.get(end..)?;
    Some((tag, full, value, rest))
}

fn der_tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len() + 6);
    out.push(tag);
    let len = value.len();
    if len < 0x80 {
        out.push(len as u8);
    } else if len <= 0xff {
        out.push(0x81);
        out.push(len as u8);
    } else if len <= 0xffff {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    } else {
        out.push(0x83);
        out.push((len >> 16) as u8);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    }
    out.extend_from_slice(value);
    out
}

/// Walks a DER X.509 Certificate's `tbsCertificate` fields.
struct TbsFields<'a> {
    serial_value: &'a [u8],
    subject_raw: &'a [u8],
    spki_value: &'a [u8],
    extensions_value: Option<&'a [u8]>,
}

fn parse_tbs_fields(cert_der: &[u8]) -> Option<TbsFields<'_>> {
    let (0x30, _, cert_body, _) = read_tlv(cert_der)? else {
        return None;
    };
    let (0x30, _, mut tbs, _) = read_tlv(cert_body)? else {
        return None;
    };
    // Optional explicit version [0]
    if tbs.first() == Some(&0xa0) {
        let (_, _, _, rest) = read_tlv(tbs)?;
        tbs = rest;
    }
    let (0x02, _, serial_value, rest) = read_tlv(tbs)? else {
        return None;
    };
    let (0x30, _, _, rest) = read_tlv(rest)? else {
        return None;
    }; // signature AlgorithmIdentifier
    let (0x30, _, _, rest) = read_tlv(rest)? else {
        return None;
    }; // issuer
    let (0x30, _, _, rest) = read_tlv(rest)? else {
        return None;
    }; // validity
    let (0x30, subject_raw, _, rest) = read_tlv(rest)? else {
        return None;
    }; // subject
    let (0x30, _, spki_value, mut rest) = read_tlv(rest)? else {
        return None;
    }; // subjectPublicKeyInfo

    let mut extensions_value = None;
    while !rest.is_empty() {
        let (tag, _, val, next) = read_tlv(rest)?;
        if tag == 0xa3 {
            // extensions [3] EXPLICIT SEQUENCE OF Extension
            extensions_value = Some(val);
            break;
        }
        rest = next;
    }

    Some(TbsFields {
        serial_value,
        subject_raw,
        spki_value,
        extensions_value,
    })
}

fn extract_spki_key_bytes(cert_der: &[u8]) -> Option<&[u8]> {
    let tbs = parse_tbs_fields(cert_der)?;
    let (0x30, _, _, rest) = read_tlv(tbs.spki_value)? else {
        return None;
    }; // AlgorithmIdentifier
    let (0x03, _, bit_string, _) = read_tlv(rest)? else {
        return None;
    }; // BIT STRING
    // First byte of BIT STRING is unused-bit count (0 for public keys).
    bit_string.get(1..)
}

// OID 1.3.6.1.5.5.7.1.1 (id-pe-authorityInfoAccess)
const OID_AIA: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01];
// OID 1.3.6.1.5.5.7.48.1 (id-ad-ocsp)
const OID_AD_OCSP: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01];
// OID 1.3.6.1.5.5.7.48.1.1 (id-pkix-ocsp-basic)
const OID_OCSP_BASIC: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01, 0x01];
// OID 1.3.14.3.2.26 (SHA-1)
const OID_SHA1: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];

fn extract_ocsp_uri(cert_der: &[u8]) -> Option<String> {
    let tbs = parse_tbs_fields(cert_der)?;
    let exts_wrapper = tbs.extensions_value?;
    let (0x30, _, mut exts, _) = read_tlv(exts_wrapper)? else {
        return None;
    };
    while !exts.is_empty() {
        let (0x30, _, ext, next) = read_tlv(exts)? else {
            break;
        };
        exts = next;
        let (0x06, _, oid, rest) = read_tlv(ext)? else {
            continue;
        };
        if oid != OID_AIA {
            continue;
        }
        // Optional critical BOOLEAN
        let mut r = rest;
        if r.first() == Some(&0x01) {
            let (_, _, _, n) = read_tlv(r)?;
            r = n;
        }
        let (0x04, _, octets, _) = read_tlv(r)? else {
            continue;
        };
        let (0x30, _, mut descriptions, _) = read_tlv(octets)? else {
            continue;
        };
        while !descriptions.is_empty() {
            let (0x30, _, desc, dnext) = read_tlv(descriptions)? else {
                break;
            };
            descriptions = dnext;
            let (0x06, _, method, loc_rest) = read_tlv(desc)? else {
                continue;
            };
            if method != OID_AD_OCSP {
                continue;
            }
            let (0x86, _, uri_bytes, _) = read_tlv(loc_rest)? else {
                continue;
            };
            if let Ok(uri) = std::str::from_utf8(uri_bytes)
                && (uri.starts_with("http://") || uri.starts_with("https://"))
            {
                return Some(uri.to_string());
            }
        }
    }
    None
}

fn sha1_digest(bytes: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

pub(crate) fn build_ocsp_request(leaf_der: &[u8], issuer_der: &[u8]) -> Option<Vec<u8>> {
    let leaf_tbs = parse_tbs_fields(leaf_der)?;
    let issuer_tbs = parse_tbs_fields(issuer_der)?;
    let issuer_key = extract_spki_key_bytes(issuer_der)?;

    let name_hash = sha1_digest(issuer_tbs.subject_raw);
    let key_hash = sha1_digest(issuer_key);

    let mut alg_id = der_tlv(0x06, OID_SHA1);
    alg_id.extend_from_slice(&[0x05, 0x00]); // NULL
    let hash_alg = der_tlv(0x30, &alg_id);

    let mut cert_id_inner = Vec::new();
    cert_id_inner.extend_from_slice(&hash_alg);
    cert_id_inner.extend_from_slice(&der_tlv(0x04, &name_hash));
    cert_id_inner.extend_from_slice(&der_tlv(0x04, &key_hash));
    cert_id_inner.extend_from_slice(&der_tlv(0x02, leaf_tbs.serial_value));
    let cert_id = der_tlv(0x30, &cert_id_inner);

    let single_req = der_tlv(0x30, &cert_id);
    let req_list = der_tlv(0x30, &single_req);
    let tbs_req = der_tlv(0x30, &req_list);
    Some(der_tlv(0x30, &tbs_req))
}

pub(crate) fn parse_ocsp_response(resp_der: &[u8]) -> RevocationStatus {
    match parse_ocsp_response_inner(resp_der) {
        Some(status) => status,
        None => RevocationStatus::Unknown("Unrecognized OCSP response".to_string()),
    }
}

fn parse_ocsp_response_inner(resp_der: &[u8]) -> Option<RevocationStatus> {
    let (0x30, _, body, _) = read_tlv(resp_der)? else {
        return None;
    };
    let (0x0a, _, status_bytes, rest) = read_tlv(body)? else {
        return None;
    };
    let status = *status_bytes.first()?;
    if status != 0 {
        let label = match status {
            1 => "malformedRequest",
            2 => "internalError",
            3 => "tryLater",
            5 => "sigRequired",
            6 => "unauthorized",
            _ => "error",
        };
        return Some(RevocationStatus::Unknown(format!("OCSP status: {label}")));
    }
    let (0xa0, _, resp_bytes_wrap, _) = read_tlv(rest)? else {
        return None;
    };
    let (0x30, _, resp_bytes, _) = read_tlv(resp_bytes_wrap)? else {
        return None;
    };
    let (0x06, _, resp_type, rb_rest) = read_tlv(resp_bytes)? else {
        return None;
    };
    if resp_type != OID_OCSP_BASIC {
        return None;
    }
    let (0x04, _, basic_octets, _) = read_tlv(rb_rest)? else {
        return None;
    };
    let (0x30, _, basic_body, _) = read_tlv(basic_octets)? else {
        return None;
    };
    let (0x30, _, mut tbs_resp, _) = read_tlv(basic_body)? else {
        return None;
    };
    // Optional version [0]
    if tbs_resp.first() == Some(&0xa0) {
        let (_, _, _, n) = read_tlv(tbs_resp)?;
        tbs_resp = n;
    }
    // responderID ([1] byName or [2] byKey)
    let (_, _, _, tbs_resp) = read_tlv(tbs_resp)?;
    // producedAt (GeneralizedTime)
    let (_, _, _, tbs_resp) = read_tlv(tbs_resp)?;
    // responses SEQUENCE OF SingleResponse
    let (0x30, _, responses, _) = read_tlv(tbs_resp)? else {
        return None;
    };
    let (0x30, _, single, _) = read_tlv(responses)? else {
        return None;
    };
    // certID
    let (0x30, _, _, s_rest) = read_tlv(single)? else {
        return None;
    };
    // certStatus CHOICE: [0] IMPLICIT NULL (good), [1] IMPLICIT RevokedInfo, [2] IMPLICIT NULL (unknown)
    let (cs_tag, _, cs_val, _) = read_tlv(s_rest)?;
    match cs_tag {
        0x80 => Some(RevocationStatus::Good),
        0xa1 => {
            let (revoked_at, reason) = parse_revoked_info(cs_val);
            Some(RevocationStatus::Revoked { reason, revoked_at })
        }
        0x82 => Some(RevocationStatus::Unknown("OCSP returned unknown".to_string())),
        _ => None,
    }
}

fn parse_revoked_info(val: &[u8]) -> (Option<String>, Option<String>) {
    let Some((0x18, _, time_bytes, rest)) = read_tlv(val) else {
        return (None, None);
    };
    let revoked_at = format_generalized_time(time_bytes);
    let reason = if rest.first() == Some(&0xa0)
        && let Some((_, _, wrap, _)) = read_tlv(rest)
        && let Some((0x0a, _, r_bytes, _)) = read_tlv(wrap)
        && let Some(&code) = r_bytes.first()
    {
        Some(
            match code {
                0 => "unspecified",
                1 => "keyCompromise",
                2 => "cACompromise",
                3 => "affiliationChanged",
                4 => "superseded",
                5 => "cessationOfOperation",
                6 => "certificateHold",
                8 => "removeFromCRL",
                9 => "privilegeWithdrawn",
                10 => "aACompromise",
                _ => "revoked",
            }
            .to_string(),
        )
    } else {
        None
    };
    (revoked_at, reason)
}

fn format_generalized_time(bytes: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(bytes).ok()?;
    if s.len() >= 12 {
        Some(format!(
            "{}-{}-{} {}:{} UTC",
            &s[0..4],
            &s[4..6],
            &s[6..8],
            &s[8..10],
            &s[10..12]
        ))
    } else if s.len() >= 8 {
        Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap_basic_response(cert_status_tlv: &[u8]) -> Vec<u8> {
        let cert_id = der_tlv(0x30, &[]);
        let mut single = cert_id;
        single.extend_from_slice(cert_status_tlv);
        let single_seq = der_tlv(0x30, &single);
        let responses = der_tlv(0x30, &single_seq);

        let mut tbs = Vec::new();
        tbs.extend_from_slice(&der_tlv(0xa2, &der_tlv(0x04, &[0u8; 20]))); // responderID
        tbs.extend_from_slice(&der_tlv(0x18, b"20261224053000Z")); // producedAt
        tbs.extend_from_slice(&responses);
        let tbs_seq = der_tlv(0x30, &tbs);

        let basic_resp = der_tlv(0x30, &tbs_seq);
        let mut resp_bytes = der_tlv(0x06, OID_OCSP_BASIC);
        resp_bytes.extend_from_slice(&der_tlv(0x04, &basic_resp));
        let mut outer = der_tlv(0x0a, &[0x00]); // successful
        outer.extend_from_slice(&der_tlv(0xa0, &der_tlv(0x30, &resp_bytes)));
        der_tlv(0x30, &outer)
    }

    #[test]
    fn parses_good_and_revoked_ocsp_responses() {
        let good = wrap_basic_response(&[0x80, 0x00]);
        assert_eq!(parse_ocsp_response(&good), RevocationStatus::Good);

        let mut revoked_info = der_tlv(0x18, b"20260324171400Z");
        revoked_info.extend_from_slice(&der_tlv(0xa0, &der_tlv(0x0a, &[6])));
        let revoked = wrap_basic_response(&der_tlv(0xa1, &revoked_info));
        assert_eq!(
            parse_ocsp_response(&revoked),
            RevocationStatus::Revoked {
                reason: Some("certificateHold".to_string()),
                revoked_at: Some("2026-03-24 17:14 UTC".to_string()),
            }
        );
    }

    #[test]
    fn builds_valid_ocsp_request_from_generated_cert() {
        let key_pair = rcgen::KeyPair::generate(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["test.local".to_string()]);
        params.key_pair = Some(key_pair);
        let der = rcgen::Certificate::from_params(params)
            .unwrap()
            .serialize_der()
            .unwrap();
        let req = build_ocsp_request(&der, &der).unwrap();
        assert_eq!(req[0], 0x30);
        assert!(req.len() > 40);
    }
}
