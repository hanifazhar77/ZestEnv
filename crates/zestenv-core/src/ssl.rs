use anyhow::{Context, Result};
use rcgen::{BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, KeyPair, SanType};
use std::path::Path;

pub struct GeneratedCert {
    pub cert_pem_path: String,
    pub key_pem_path: String,
}

/// Generates a local ZestEnv Root CA and a wildcard certificate for `*.<suffix>` inside `ssl_dir`.
pub fn ensure_local_ssl(ssl_dir: &Path, domain_suffix: &str) -> Result<GeneratedCert> {
    std::fs::create_dir_all(ssl_dir)?;

    let ca_cert_path = ssl_dir.join("zestenv-ca.crt");
    let ca_key_path = ssl_dir.join("zestenv-ca.key");
    let wildcard_cert_path = ssl_dir.join(format!("wildcard.{}.crt", domain_suffix));
    let wildcard_key_path = ssl_dir.join(format!("wildcard.{}.key", domain_suffix));

    if wildcard_cert_path.exists() && wildcard_key_path.exists() {
        return Ok(GeneratedCert {
            cert_pem_path: wildcard_cert_path.to_string_lossy().to_string(),
            key_pem_path: wildcard_key_path.to_string_lossy().to_string(),
        });
    }

    // Generate Root CA
    let mut ca_params = CertificateParams::default();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let mut ca_dn = DistinguishedName::new();
    ca_dn.push(DnType::CommonName, "ZestEnv Local Development Root CA");
    ca_dn.push(DnType::OrganizationName, "ZestEnv");
    ca_params.distinguished_name = ca_dn;

    let ca_key = KeyPair::generate().context("Failed to generate CA keypair")?;
    let ca_cert = ca_params
        .self_signed(&ca_key)
        .context("Failed to self-sign CA cert")?;

    std::fs::write(&ca_cert_path, ca_cert.pem())?;
    std::fs::write(&ca_key_path, ca_key.serialize_pem())?;

    // Generate wildcard cert signed by Root CA
    let wildcard_dns = format!("*.{}", domain_suffix);
    let mut leaf_params = CertificateParams::new(vec![
        wildcard_dns.clone(),
        domain_suffix.to_string(),
        "localhost".to_string(),
    ])?;
    let mut leaf_dn = DistinguishedName::new();
    leaf_dn.push(DnType::CommonName, &wildcard_dns);
    leaf_params.distinguished_name = leaf_dn;
    leaf_params.subject_alt_names.push(SanType::IpAddress(
        "127.0.0.1".parse().expect("valid loopback ip"),
    ));

    let leaf_key = KeyPair::generate().context("Failed to generate leaf keypair")?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &ca_cert, &ca_key)
        .context("Failed to sign wildcard cert")?;

    std::fs::write(&wildcard_cert_path, leaf_cert.pem())?;
    std::fs::write(&wildcard_key_path, leaf_key.serialize_pem())?;

    Ok(GeneratedCert {
        cert_pem_path: wildcard_cert_path.to_string_lossy().to_string(),
        key_pem_path: wildcard_key_path.to_string_lossy().to_string(),
    })
}
