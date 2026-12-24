use std::{fs, path::PathBuf, vec};

use apple_codesign::{
    SigningSettings,
    cryptography::{InMemoryPrivateKey, PrivateKey},
};
// TODO: why do we have pem and pem_rfc7468 deps again?
use pem_rfc7468::{LineEnding, encode_string};
use rand::rngs::OsRng;
use rcgen::{DnType, KeyPair, PKCS_RSA_SHA256};
use rsa::{
    RsaPrivateKey,
    pkcs1::EncodeRsaPublicKey,
    pkcs8::{DecodePrivateKey, EncodePrivateKey},
};
use x509_certificate::{CapturedX509Certificate, X509Certificate};

use crate::{
    Error,
    developer::{DeveloperSession, qh::certs::Cert},
    secrets,
    utils::key_file,
};

pub(crate) const MACHINE_NAME: &str = "AltStore";

/// Parsed metadata from an X.509 signing certificate (used for UI inspection & validation).
#[derive(Debug, Clone)]
pub struct CertificateInfo {
    pub common_name: String,
    pub team_id: Option<String>,
    pub serial_number: String,
    pub expires_at: String,
    pub is_expired: bool,
}

pub struct CertificateIdentity {
    pub cert: Option<CapturedX509Certificate>,
    pub extra_certs: Vec<CapturedX509Certificate>,
    pub key: Option<Box<dyn PrivateKey>>,
    pub machine_id: Option<String>,
    pub serial_number: Option<String>,
    pub p12_data: Option<Vec<u8>>,
    pub new: bool,
}

impl CertificateIdentity {
    /// Loads a `.p12` / `.pfx` PKCS#12 archive with its password into a signing identity.
    /// Handles both linked `PrivateKeyChain` entries and unlinked key+cert bags, while
    /// preserving any intermediate CA certificates bundled in the `.p12`.
    pub fn from_p12(data: &[u8], password: &str) -> Result<Self, Error> {
        let store = p12_keystore::KeyStore::from_pkcs12(data, password).map_err(|e| {
            Error::Certificate(format!(
                "Could not open .p12 file (wrong password or unsupported format): {e}"
            ))
        })?;

        let (key_der, cert_der, extra_ders) = if let Some((_, chain)) = store.private_key_chain() {
            // Some third-party .p12 exports put WWDR/Root CAs before the leaf cert.
            // Prefer the first certificate that is not a CA certificate.
            let parsed_chain: Vec<_> = chain
                .chain()
                .iter()
                .map(|c| {
                    let der = c.as_der().to_vec();
                    let is_ca = CapturedX509Certificate::from_der(der.clone())
                        .ok()
                        .and_then(|x| x.subject_common_name())
                        .is_some_and(|cn| {
                            cn.starts_with("Apple Worldwide Developer Relations")
                                || cn.starts_with("Apple Root CA")
                                || cn.starts_with("Apple Inc. Root Certificate")
                        });
                    (der, is_ca)
                })
                .collect();
            let leaf_idx = parsed_chain
                .iter()
                .position(|(_, is_ca)| !*is_ca)
                .unwrap_or(0);
            let leaf = parsed_chain
                .get(leaf_idx)
                .map(|(der, _)| der.clone())
                .ok_or_else(|| Error::Certificate("The .p12 file contains no certificate".into()))?;
            let extras: Vec<Vec<u8>> = parsed_chain
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i != leaf_idx)
                .map(|(_, (der, _))| der)
                .collect();
            (chain.key().to_vec(), leaf, extras)
        } else {
            let mut key_found = None;
            let mut cert_found = None;
            let mut extras = Vec::new();
            for (_, entry) in store.entries() {
                match entry {
                    p12_keystore::KeyStoreEntry::PrivateKeyChain(chain) => {
                        if key_found.is_none() {
                            key_found = Some(chain.key().to_vec());
                        }
                        if cert_found.is_none()
                            && let Some(c) = chain.chain().first()
                        {
                            cert_found = Some(c.as_der().to_vec());
                            extras.extend(
                                chain
                                    .chain()
                                    .iter()
                                    .skip(1)
                                    .map(|ec| ec.as_der().to_vec()),
                            );
                        }
                    }
                    p12_keystore::KeyStoreEntry::Certificate(cert) => {
                        if cert_found.is_none() {
                            cert_found = Some(cert.as_der().to_vec());
                        } else {
                            extras.push(cert.as_der().to_vec());
                        }
                    }
                    _ => {}
                }
            }
            (
                key_found
                    .ok_or_else(|| Error::Certificate("The .p12 file contains no private key".into()))?,
                cert_found
                    .ok_or_else(|| Error::Certificate("The .p12 file contains no certificate".into()))?,
                extras,
            )
        };

        let captured = CapturedX509Certificate::from_der(cert_der)?;
        let extra_certs: Vec<CapturedX509Certificate> = extra_ders
            .into_iter()
            .filter_map(|der| CapturedX509Certificate::from_der(der).ok())
            .collect();
        let priv_key = InMemoryPrivateKey::from_pkcs8_der(&key_der)
            .or_else(|_| InMemoryPrivateKey::from_pkcs1_der(&key_der))?;
        let serial_number = captured
            .serial_number_asn1()
            .as_slice()
            .iter()
            .fold(String::new(), |mut s, b| {
                use std::fmt::Write;
                let _ = write!(&mut s, "{b:02X}");
                s
            });

        Ok(Self {
            cert: Some(captured),
            extra_certs,
            key: Some(Box::new(priv_key)),
            machine_id: None,
            serial_number: Some(serial_number),
            p12_data: Some(data.to_vec()),
            new: false,
        })
    }

    /// Generates a fresh RSA-2048 private key and Apple-compatible PKCS#10 CSR
    /// (`.certSigningRequest`) purely in Rust — no macOS or OpenSSL CLI required.
    pub fn generate_csr_and_key(common_name: &str, email: &str) -> Result<(String, String), Error> {
        let mut rng = OsRng;
        let rsa_key = RsaPrivateKey::new(&mut rng, 2048)
            .map_err(|e| Error::Certificate(format!("Failed to generate RSA-2048 key: {e}")))?;
        let key_pem = rsa_key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|e| Error::Certificate(format!("Failed to encode private key PEM: {e}")))?
            .to_string();

        let key_pair = KeyPair::from_pem(&key_pem)
            .map_err(|e| Error::Certificate(format!("Failed to load key pair for CSR: {e}")))?;
        let mut params = rcgen::CertificateParams::new(vec![]);
        params.alg = &PKCS_RSA_SHA256;
        params.key_pair = Some(key_pair);
        params
            .distinguished_name
            .push(DnType::CommonName, common_name.trim());
        if !email.trim().is_empty() {
            params
                .distinguished_name
                .push(DnType::CustomDnType(vec![1, 2, 840, 113549, 1, 9, 1]), email.trim());
        }
        let csr_pem = rcgen::Certificate::from_params(params)
            .map_err(|e| Error::Certificate(format!("Failed to build CSR: {e}")))?
            .serialize_request_pem()
            .map_err(|e| Error::Certificate(format!("Failed to encode CSR PEM: {e}")))?;

        Ok((key_pem, csr_pem))
    }

    /// Packages an Apple-signed `.cer` (DER or PEM) and its matching private key (PEM or DER)
    /// into a standard password-protected `.p12` PKCS#12 archive, verifying both parse cleanly.
    pub fn create_p12_from_cer_and_key(
        cer_bytes: &[u8],
        key_bytes: &[u8],
        password: &str,
        friendly_name: &str,
    ) -> Result<Vec<u8>, Error> {
        let cert_der = if let Ok(parsed) = pem::parse(cer_bytes) {
            parsed.contents().to_vec()
        } else {
            cer_bytes.to_vec()
        };
        let key_der = if let Ok(parsed) = pem::parse(key_bytes) {
            parsed.contents().to_vec()
        } else {
            key_bytes.to_vec()
        };

        // Validate both the X.509 certificate and the private key before packing.
        let _ = CapturedX509Certificate::from_der(cert_der.clone())?;
        let _ = InMemoryPrivateKey::from_pkcs8_der(&key_der)
            .or_else(|_| InMemoryPrivateKey::from_pkcs1_der(&key_der))
            .map_err(|e| Error::Certificate(format!("Invalid private key file: {e}")))?;

        let cert = p12_keystore::Certificate::from_der(&cert_der)
            .map_err(|e| Error::Certificate(format!("Invalid .cer certificate: {e}")))?;
        let local_key_id = {
            use sha1::{Digest, Sha1};
            let mut hasher = Sha1::new();
            hasher.update(&key_der);
            hasher.finalize()[..8].to_vec()
        };

        let key_chain = p12_keystore::PrivateKeyChain::new(key_der, local_key_id, vec![cert]);
        let mut keystore = p12_keystore::KeyStore::new();
        let entry_name = if friendly_name.trim().is_empty() {
            "ktool"
        } else {
            friendly_name.trim()
        };
        keystore.add_entry(
            entry_name,
            p12_keystore::KeyStoreEntry::PrivateKeyChain(key_chain),
        );
        keystore
            .writer(password)
            .write()
            .map_err(|e| Error::Certificate(format!("Failed to write .p12 archive: {e}")))
    }

    /// Reads display metadata (CN, Team ID, serial, expiry) from this certificate identity.
    pub fn info(&self) -> Result<CertificateInfo, Error> {
        let cert = self.cert.as_ref().ok_or(Error::CertificatePemMissing)?;
        let common_name = cert
            .subject_common_name()
            .unwrap_or_else(|| "Unknown certificate".to_string());
        let team_id = cert
            .subject_name()
            .iter_attributes()
            .find(|tv| tv.typ.as_ref() == [0x55, 0x04, 0x0B])
            .and_then(|tv| tv.to_string().ok());
        let serial_number = self
            .serial_number
            .clone()
            .unwrap_or_else(|| "—".to_string());
        let not_after = cert.validity_not_after();
        let expires_at = not_after.format("%Y-%m-%d").to_string();
        let is_expired = not_after.timestamp() < chrono::Utc::now().timestamp();
        Ok(CertificateInfo {
            common_name,
            team_id,
            serial_number,
            expires_at,
            is_expired,
        })
    }

    /// Loads a certificate identity from raw DER certificate bytes and PKCS#8 PEM private key bytes.
    pub fn from_der_and_pkcs8_pem(cert_der: &[u8], key_pem: &str, serial: String) -> Result<Self, Error> {
        let cert = CapturedX509Certificate::from_der(cert_der)?;
        let key_der = pem::parse(key_pem).map_err(Error::Pem)?.into_contents();
        let key = InMemoryPrivateKey::from_pkcs8_der(&key_der)
            .or_else(|_| InMemoryPrivateKey::from_pkcs1_der(&key_der))?;
        Ok(Self {
            cert: Some(cert),
            extra_certs: Vec::new(),
            key: Some(Box::new(key)),
            machine_id: None,
            serial_number: Some(serial),
            p12_data: None,
            new: false,
        })
    }
    // Use for cli context or if you actually store pems? why would you do that though
    pub async fn new_with_paths(paths: Option<Vec<PathBuf>>) -> Result<Self, Error> {
        let mut cert = Self {
            cert: None,
            extra_certs: Vec::new(),
            key: None,
            machine_id: None,
            p12_data: None,
            serial_number: None,
            new: false,
        };

        if let Some(paths) = paths {
            for path in &paths {
                let pem_data = fs::read(path)?;
                cert.resolve_certificate_from_contents(pem_data)?;
            }
        }

        Ok(cert)
    }

    pub async fn new_with_session(
        session: &DeveloperSession,
        config_path: PathBuf,
        machine_name: Option<String>,
        team_id: &String,
        is_export: bool,
        on_certificate_reset: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<Self, Error> {
        let machine_name = machine_name.unwrap_or_else(|| MACHINE_NAME.to_string());

        let key_dir = Self::key_dir(config_path, team_id)?;

        let mut identity = Self {
            cert: None,
            extra_certs: Vec::new(),
            key: None,
            machine_id: None,
            p12_data: None,
            serial_number: None,
            new: false,
        };

        // To same some unnecessary requests, we're going to list our certificates first here
        // then pass them into the necessary functions that need it, if the functions absolutely
        // need to request certificates (after submitting a CSR, for example), they can do so
        let certs = session.qh_list_certs(team_id).await?.certificates;

        // Only the key will be stored, certificate can just be gotten via the request
        // request we've made, by trying to match our public key with the requests public key
        let key_pair: [Vec<u8>; 2] = if let Some(key_string) = key_file::load(&key_dir, secrets::vault())?
        {
            let priv_key = RsaPrivateKey::from_pkcs8_pem(&key_string)?;

            if let Some(certificate) = identity
                .find_certificate(certs.clone(), &priv_key, &machine_name)
                .await?
            {
                let cert_pem = encode_string(
                    "CERTIFICATE",
                    LineEnding::LF,
                    certificate
                        .cert_content
                        .ok_or(Error::CertificatePemMissing)?
                        .as_ref(),
                )
                .unwrap();
                let key_pem = priv_key.to_pkcs8_pem(Default::default())?.to_string();

                [cert_pem.into_bytes(), key_pem.into_bytes()]
            } else {
                let (certificate, priv_key) = identity
                    .request_new_certificate(
                        session,
                        team_id,
                        &machine_name,
                        certs,
                        on_certificate_reset,
                    )
                    .await?;

                let cert_pem = encode_string(
                    "CERTIFICATE",
                    LineEnding::LF,
                    certificate
                        .cert_content
                        .ok_or(Error::CertificatePemMissing)?
                        .as_ref(),
                )
                .unwrap();
                let key_pem = priv_key.to_pkcs8_pem(Default::default())?.to_string();

                key_file::save(&key_dir, secrets::vault(), &key_pem)?;
                identity.new = true;
                [cert_pem.into_bytes(), key_pem.into_bytes()]
            }
        } else {
            let (cert, priv_key) = identity
                .request_new_certificate(
                    session,
                    team_id,
                    &machine_name,
                    certs,
                    on_certificate_reset,
                )
                .await?;
            let cert_pem = encode_string(
                "CERTIFICATE",
                LineEnding::LF,
                cert.cert_content
                    .ok_or(Error::CertificatePemMissing)?
                    .as_ref(),
            )
            .unwrap();
            let key_pem = priv_key.to_pkcs8_pem(Default::default())?.to_string();

            key_file::save(&key_dir, secrets::vault(), &key_pem)?;
            identity.new = true;
            [cert_pem.into_bytes(), key_pem.into_bytes()]
        };

        // TODO: this may be horrendious
        if let Some(p12_data) = identity.create_pkcs12(&key_pair, is_export) {
            identity.p12_data = Some(p12_data);
        }

        for pem in key_pair {
            identity.resolve_certificate_from_contents(pem)?;
        }

        Ok(identity)
    }

    // <config_path>/keys/<team_id>
    fn key_dir(path: PathBuf, team_id: &String) -> Result<PathBuf, Error> {
        let dir = path.join("keys").join(team_id);

        fs::create_dir_all(&dir)?;

        Ok(dir)
    }

    fn set_machine_id(&mut self, machine_id: String) {
        self.machine_id = Some(machine_id);
    }

    fn set_serial_number(&mut self, serial_number: String) {
        self.serial_number = Some(serial_number);
    }

    // TODO: cleanest p12 code of them all
    // the main horror about p12 creation is that we rely on p12-keystore which is
    // just another unnecessary dependency, but the p12 crate that applecodesign-rs
    // uses has no support for modern encryption, hopefully this doesn't add that
    // much more bloat
    pub fn create_pkcs12(&self, data: &[Vec<u8>; 2], is_export: bool) -> Option<Vec<u8>> {
        let cert_der = pem::parse(&data[0]).ok()?.contents().to_vec();
        let key_der = pem::parse(&data[1]).ok()?.contents().to_vec();

        let cert = p12_keystore::Certificate::from_der(&cert_der).ok()?;

        let local_key_id = {
            use sha1::{Digest, Sha1};
            let mut hasher = Sha1::new();
            hasher.update(&key_der);
            let hash = hasher.finalize();
            hash[..8].to_vec()
        };

        let key_chain = p12_keystore::PrivateKeyChain::new(key_der, local_key_id, vec![cert]);

        let mut keystore = p12_keystore::KeyStore::new();
        keystore.add_entry(
            "ktool",
            p12_keystore::KeyStoreEntry::PrivateKeyChain(key_chain),
        );

        // when exporting the user has no idea what the password is, just dont set one
        // otherwise, when not exporting (used for SideStore/AltStore) we use the
        // machine_id since it needs it to locate a matching certificate
        let password = if is_export {
            "".to_string()
        } else {
            self.machine_id.as_deref().unwrap_or("").to_string()
        };

        let writer = keystore.writer(&password);
        writer.write().ok()
    }

    // applecodesign-rs needs our contents as strings to sign
    fn resolve_certificate_from_contents(&mut self, contents: Vec<u8>) -> Result<(), Error> {
        for pem in pem::parse_many(contents).map_err(Error::Pem)? {
            match pem.tag() {
                "CERTIFICATE" => {
                    self.cert = Some(CapturedX509Certificate::from_der(pem.contents())?);
                }
                "PRIVATE KEY" => {
                    self.key = Some(Box::new(InMemoryPrivateKey::from_pkcs8_der(
                        pem.contents(),
                    )?));
                }
                "RSA PRIVATE KEY" => {
                    self.key = Some(Box::new(InMemoryPrivateKey::from_pkcs1_der(
                        pem.contents(),
                    )?));
                }
                tag => log::debug!("(unhandled PEM tag {}; ignoring)", tag),
            }
        }

        Ok(())
    }
}

impl CertificateIdentity {
    async fn find_certificate(
        &mut self,
        certs: Vec<Cert>,
        priv_key: &RsaPrivateKey,
        machine_name: &str,
    ) -> Result<Option<Cert>, Error> {
        let pub_key_der_obj = priv_key.to_public_key().to_pkcs1_der()?.as_bytes().to_vec();

        for cert in certs {
            if cert.machine_name.as_deref() == Some(machine_name)
                && let Some(cert_content) = &cert.cert_content {
                    let parsed_cert = X509Certificate::from_der(cert_content)?;
                    if pub_key_der_obj == parsed_cert.public_key_data().as_ref() {
                        // We need to save the machine_id for our P12
                        if let Some(ref machine_id) = cert.machine_id {
                            self.set_machine_id(machine_id.clone());
                        }

                        self.set_serial_number(cert.serial_number.clone());

                        return Ok(Some(cert));
                    }
                }
        }

        Ok(None)
    }

    async fn request_new_certificate(
        &mut self,
        session: &DeveloperSession,
        team_id: &String,
        machine_name: &String,
        certs: Vec<Cert>,
        mut on_certificate_reset: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<(Cert, RsaPrivateKey), Error> {
        let priv_key = RsaPrivateKey::new(&mut OsRng, 2048)?;
        let priv_key_der = priv_key.to_pkcs8_der()?;
        let priv_key_pair = KeyPair::from_der(priv_key_der.as_bytes())?;

        let mut params = rcgen::CertificateParams::new(vec![]);
        params.alg = &PKCS_RSA_SHA256;
        params.key_pair = Some(priv_key_pair);

        let dn = &mut params.distinguished_name;
        dn.push(DnType::CountryName, "US");
        dn.push(DnType::StateOrProvinceName, "STATE");
        dn.push(DnType::LocalityName, "LOCAL");
        dn.push(DnType::OrganizationName, "ORGNIZATION");
        dn.push(DnType::CommonName, "CN");

        let cert_csr = rcgen::Certificate::from_params(params)?.serialize_request_pem()?;

        let cert_serial_numbers = certs
            .iter()
            .map(|c| c.serial_number.clone())
            .collect::<Vec<_>>();
        let mut warned_about_reset = false;

        // When we submit a CSR theres a high chance of it failing, at least
        // on free developer accounts, we put it in a loop so whenever it does
        // fail, we also look through all of our existing certificates through
        // the api until we have a success on a single revokage, then we can
        // successfully submit our csr, but if we just cannot at all, return
        // an error
        let cert_id = loop {
            match session
                .qh_submit_cert_csr(team_id, cert_csr.clone(), machine_name)
                .await
            {
                Ok(id) => break id,
                Err(e) => {
                    // 7460 is for too many certificates (I think)
                    if matches!(&e, Error::DeveloperApi { result_code, .. } if *result_code == 7460)
                    {
                        if !warned_about_reset {
                            if let Some(callback) = on_certificate_reset.as_deref_mut()
                                && !callback() {
                                    return Err(Error::Certificate(
                                        "Certificate reset cancelled".into(),
                                    ));
                                }
                            warned_about_reset = true;
                        }

                        // Try to revoke certificates from the candidate list
                        let mut revoked_any = false;
                        for cid in &cert_serial_numbers {
                            if session.qh_revoke_cert(team_id, cid).await.is_ok() {
                                log::warn!("Revoked certificate with serial number {}", cid);
                                revoked_any = true;
                                break;
                            }
                        }

                        if revoked_any {
                            continue;
                        } else {
                            return Err(Error::Certificate(
                                "Too many certificates and failed to revoke any".into(),
                            ));
                        }
                    }

                    return Err(e);
                }
            }
        }
        .cert_request;

        // We need to save the machine_id for our P12
        if let Some(ref machine_id) = cert_id.machine_id {
            self.set_machine_id(machine_id.clone());
        }

        self.set_serial_number(cert_id.serial_num.clone());

        // We request again, and hope this has our new certificate
        // ready.... if not then woops... thats too bad isnt it
        let certs = session
            .qh_list_certs(team_id)
            .await?
            .certificates
            .into_iter()
            .find(|c| c.certificate_id == cert_id.certificate_id);

        Ok((certs.ok_or(Error::CertificatePemMissing)?, priv_key))
    }
}

impl CertificateIdentity {
    pub fn load_into_signing_settings<'settings, 'slf: 'settings>(
        &'slf self,
        settings: &'settings mut SigningSettings<'slf>,
    ) -> Result<(), Error> {
        let signing_cert = self.cert.clone().ok_or(Error::CertificatePemMissing)?;
        let signing_key = self.key.as_ref().ok_or(Error::CertificatePemMissing)?;

        settings.set_signing_key(signing_key.as_key_info_signer(), signing_cert);
        settings.set_signing_time(chrono::Utc::now());
        let chained = settings.chain_apple_certificates();
        if chained.is_none() {
            for extra in &self.extra_certs {
                settings.chain_certificate(extra.clone());
            }
        }
        settings.set_team_id_from_signing_certificate();

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_csr_and_round_trip_p12_works() {
        let (key_pem, csr_pem) =
            CertificateIdentity::generate_csr_and_key("kTool Test", "test@example.com")
                .unwrap();
        assert!(key_pem.contains("BEGIN PRIVATE KEY"));
        assert!(csr_pem.contains("BEGIN CERTIFICATE REQUEST"));

        // Create a self-signed DER cert from the same key to verify .cer + .key -> .p12 -> from_p12.
        let key_pair = KeyPair::from_pem(&key_pem).unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["ktool.local".to_string()]);
        params.alg = &PKCS_RSA_SHA256;
        params.key_pair = Some(key_pair);
        let cert_der = rcgen::Certificate::from_params(params)
            .unwrap()
            .serialize_der()
            .unwrap();
        let p12 = CertificateIdentity::create_p12_from_cer_and_key(
            &cert_der,
            key_pem.as_bytes(),
            "secret123",
            "test-entry",
        )
        .unwrap();
        let loaded = CertificateIdentity::from_p12(&p12, "secret123").unwrap();
        assert!(loaded.info().unwrap().common_name.contains("rcgen") || !loaded.info().unwrap().is_expired);
    }
}
