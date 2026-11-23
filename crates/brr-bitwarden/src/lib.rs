mod api;
mod crypto;

use std::collections::HashMap;
use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;
use brr_core::{Passkey, PasskeyInfo, Secret};
use reqwest::Client;
use rsa::PrivateKey;
use rsa::pkcs8::DecodePrivateKey;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use zeroize::Zeroizing;

use crypto::{Kdf, Key};

const LOGIN_TYPE: u8 = 1;
const KDF_PBKDF2: u8 = 0;
const KDF_ARGON2ID: u8 = 1;
// The only passkey kind Bitwarden creates; Chromium's virtual authenticator takes nothing else.
const PASSKEY_ALGORITHM: &str = "ECDSA";
const PASSKEY_CURVE: &str = "P-256";
// A credential id is stored as a GUID, or as `b64.` and base64url when it is not 16 bytes.
const CREDENTIAL_ID_B64_PREFIX: &str = "b64.";
const GUID_HEX_DIGITS: usize = 32;

pub struct Credentials {
    pub client_id: String,
    pub client_secret: Secret,
    pub master_password: Secret,
}

#[derive(Debug)]
pub struct ItemSummary {
    pub id: String,
    pub name: String,
    pub uris: Vec<String>,
    pub username: Option<String>,
    pub has_totp: bool,
    pub organization: Option<String>,
    pub passkeys: Vec<PasskeyInfo>,
}

#[derive(Debug)]
pub struct Login {
    pub username: Secret,
    pub password: Secret,
    pub totp: Option<Secret>,
    pub uris: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid Bitwarden server URL: {0}")]
    InvalidServer(String),
    #[error(
        "Bitwarden rejected the API key ({0}); check client_id and client_secret under Account settings → Security → Keys → API key"
    )]
    Auth(String),
    #[error("the master password does not unlock this Bitwarden vault; check it and connect again")]
    WrongPassword,
    #[error("brr cannot read this Bitwarden vault: unsupported {0}")]
    Unsupported(String),
    #[error(
        "Bitwarden item {0} is not a login in the last sync; run bitwarden.sync or link another item"
    )]
    NotFound(String),
    #[error("cannot reach the Bitwarden server: {0}")]
    Network(String),
    #[error("unexpected response from the Bitwarden server: {0}")]
    Protocol(String),
}

impl From<crypto::Error> for Error {
    fn from(error: crypto::Error) -> Error {
        match error {
            crypto::Error::Mac => {
                Error::Protocol("an encrypted value failed its integrity check".into())
            }
            crypto::Error::Unsupported(what) => Error::Unsupported(what),
            crypto::Error::Malformed(what) => Error::Protocol(what.into()),
        }
    }
}

// Keys stay in memory only; ciphers stay encrypted until an item is listed or typed.
pub struct Vault {
    email: String,
    user_key: Key,
    organizations: HashMap<String, Organization>,
    ciphers: Vec<Cipher>,
}

struct Organization {
    name: String,
    key: Key,
}

#[derive(Deserialize)]
struct AccessToken {
    access_token: Secret,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct KdfParams {
    kdf: u8,
    kdf_iterations: u32,
    kdf_memory: Option<u32>,
    kdf_parallelism: Option<u32>,
}

#[derive(Deserialize)]
struct SyncResponse {
    profile: Profile,
    ciphers: Vec<Cipher>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    email: String,
    key: String,
    private_key: Option<String>,
    #[serde(default)]
    organizations: Vec<ProfileOrganization>,
}

#[derive(Deserialize)]
struct ProfileOrganization {
    id: String,
    name: String,
    key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cipher {
    id: String,
    organization_id: Option<String>,
    #[serde(rename = "type")]
    kind: u8,
    name: String,
    key: Option<String>,
    login: Option<CipherLogin>,
    deleted_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CipherLogin {
    username: Option<String>,
    password: Option<String>,
    totp: Option<String>,
    uris: Option<Vec<CipherUri>>,
    fido2_credentials: Option<Vec<CipherPasskey>>,
}

#[derive(Deserialize)]
struct CipherUri {
    uri: Option<String>,
}

// Every field is an EncString.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CipherPasskey {
    credential_id: Option<String>,
    key_algorithm: Option<String>,
    key_curve: Option<String>,
    key_value: Option<String>,
    rp_id: Option<String>,
    user_handle: Option<String>,
    user_name: Option<String>,
    counter: Option<String>,
}

impl Vault {
    pub async fn open(
        http: &Client,
        server_url: &str,
        device_id: &str,
        creds: &Credentials,
    ) -> Result<Vault, Error> {
        let endpoints = api::endpoints(server_url)?;
        let token = api::token(http, &endpoints.identity, device_id, creds).await?;
        let AccessToken { access_token } = parse(&token, "token response")?;
        let sync = api::sync(http, &endpoints.api, access_token.expose()).await?;
        let master_password = Secret::new(creds.master_password.expose());
        // Key derivation takes up to seconds of CPU; keep it off the async workers.
        tokio::task::spawn_blocking(move || Vault::unlock(&token, &sync, &master_password))
            .await
            .map_err(|e| Error::Protocol(format!("unlocking the vault stopped: {e}")))?
    }

    // The offline half of `open`: the identity token response and the sync response as received.
    pub fn unlock(token: &[u8], sync: &[u8], master_password: &Secret) -> Result<Vault, Error> {
        let params: KdfParams = parse(token, "token response")?;
        let SyncResponse { profile, ciphers } = parse(sync, "sync response")?;

        let kdf = match (params.kdf, params.kdf_memory, params.kdf_parallelism) {
            (KDF_PBKDF2, _, _) => Kdf::Pbkdf2 {
                iterations: params.kdf_iterations,
            },
            (KDF_ARGON2ID, Some(memory_mib), Some(parallelism)) => Kdf::Argon2id {
                iterations: params.kdf_iterations,
                memory_mib,
                parallelism,
            },
            (KDF_ARGON2ID, _, _) => {
                return Err(Error::Protocol(
                    "Argon2id without memory or parallelism".into(),
                ));
            }
            (other, _, _) => return Err(Error::Unsupported(format!("KDF type {other}"))),
        };

        let email = profile.email.trim().to_lowercase();
        let master_key = crypto::master_key(master_password.expose(), &email, &kdf)?;
        let stretched = crypto::stretch(&master_key)?;
        let user_key = crypto::decrypt(&profile.key, &stretched).map_err(|e| match e {
            crypto::Error::Mac => Error::WrongPassword,
            e => e.into(),
        })?;
        let user_key = Key::from_bytes(&user_key)?;

        let mut organizations = HashMap::new();
        let confirmed: Vec<_> = profile
            .organizations
            .into_iter()
            .filter_map(|org| Some((org.id, org.name, org.key?)))
            .collect();
        if !confirmed.is_empty() {
            let private_key = profile
                .private_key
                .ok_or_else(|| Error::Protocol("organizations without a private key".into()))?;
            let der = crypto::decrypt(&private_key, &user_key)?;
            let private_key = PrivateKey::from_pkcs8_der(&der)
                .map_err(|_| Error::Protocol("the private key is not PKCS#8 RSA".into()))?;
            for (id, name, key) in confirmed {
                let key = Key::from_bytes(&crypto::decrypt_rsa(&key, &private_key)?)?;
                organizations.insert(id, Organization { name, key });
            }
        }

        let ciphers = ciphers
            .into_iter()
            .filter(|cipher| cipher.kind == LOGIN_TYPE && cipher.deleted_date.is_none())
            .collect();

        Ok(Vault {
            email,
            user_key,
            organizations,
            ciphers,
        })
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    // An item that fails to decrypt is left out rather than hiding every other item.
    pub fn items(&self) -> Vec<ItemSummary> {
        self.ciphers
            .iter()
            .filter_map(|cipher| self.summary(cipher).ok())
            .collect()
    }

    pub fn login(&self, item_id: &str) -> Result<Login, Error> {
        let (cipher, login) = self.find(item_id)?;
        let key = self.cipher_key(cipher)?;

        Ok(Login {
            username: decrypt_secret(login.username.as_deref(), &key)?,
            password: decrypt_secret(login.password.as_deref(), &key)?,
            totp: login
                .totp
                .as_deref()
                .map(|totp| decrypt_text(totp, &key).map(Secret::new))
                .transpose()?,
            uris: decrypt_uris(login, &key)?,
        })
    }

    // Passkeys of another algorithm are left out: the browser could not sign with them.
    pub fn passkeys(&self, item_id: &str) -> Result<Vec<Passkey>, Error> {
        let (cipher, login) = self.find(item_id)?;
        let key = self.cipher_key(cipher)?;
        let mut passkeys = Vec::new();

        for passkey in login.fido2_credentials.iter().flatten() {
            let algorithm = decrypt_text(required(&passkey.key_algorithm)?, &key)?;
            let curve = decrypt_text(required(&passkey.key_curve)?, &key)?;
            if algorithm != PASSKEY_ALGORITHM || curve != PASSKEY_CURVE {
                continue;
            }

            let counter = passkey
                .counter
                .as_deref()
                .map(|counter| decrypt_text(counter, &key))
                .transpose()?
                .map(|counter| counter.parse::<u32>())
                .transpose()
                .map_err(|_| Error::Protocol("a passkey counter is not a number".into()))?;
            passkeys.push(Passkey {
                credential_id: credential_id(&decrypt_text(
                    required(&passkey.credential_id)?,
                    &key,
                )?)?,
                rp_id: decrypt_text(required(&passkey.rp_id)?, &key)?,
                user_handle: passkey
                    .user_handle
                    .as_deref()
                    .map(|handle| decrypt_base64url(handle, &key).map(|bytes| bytes.to_vec()))
                    .transpose()?,
                user_name: passkey
                    .user_name
                    .as_deref()
                    .map(|name| decrypt_text(name, &key))
                    .transpose()?,
                private_key: decrypt_base64url(required(&passkey.key_value)?, &key)?,
                counter: counter.unwrap_or_default(),
            });
        }

        Ok(passkeys)
    }

    fn find(&self, item_id: &str) -> Result<(&Cipher, &CipherLogin), Error> {
        self.ciphers
            .iter()
            .filter(|cipher| cipher.id == item_id)
            .find_map(|cipher| Some((cipher, cipher.login.as_ref()?)))
            .ok_or_else(|| Error::NotFound(api::clean(item_id)))
    }

    fn summary(&self, cipher: &Cipher) -> Result<ItemSummary, Error> {
        let key = self.cipher_key(cipher)?;
        let login = cipher.login.as_ref();

        Ok(ItemSummary {
            id: cipher.id.clone(),
            name: decrypt_text(&cipher.name, &key)?,
            uris: login
                .map(|login| decrypt_uris(login, &key))
                .transpose()?
                .unwrap_or_default(),
            username: login
                .and_then(|login| login.username.as_deref())
                .map(|username| decrypt_text(username, &key))
                .transpose()?,
            has_totp: login.is_some_and(|login| login.totp.is_some()),
            organization: cipher
                .organization_id
                .as_ref()
                .and_then(|id| self.organizations.get(id))
                .map(|org| org.name.clone()),
            passkeys: login
                .and_then(|login| login.fido2_credentials.as_ref())
                .into_iter()
                .flatten()
                .map(|passkey| -> Result<PasskeyInfo, Error> {
                    Ok(PasskeyInfo {
                        rp_id: decrypt_text(required(&passkey.rp_id)?, &key)?,
                        user_name: passkey
                            .user_name
                            .as_deref()
                            .map(|name| decrypt_text(name, &key))
                            .transpose()?,
                    })
                })
                .collect::<Result<_, _>>()?,
        })
    }

    fn cipher_key(&self, cipher: &Cipher) -> Result<Key, Error> {
        let base = match &cipher.organization_id {
            Some(id) => {
                &self
                    .organizations
                    .get(id)
                    .ok_or_else(|| {
                        Error::Protocol("an item belongs to an unknown organization".into())
                    })?
                    .key
            }
            None => &self.user_key,
        };

        match &cipher.key {
            Some(item_key) => Ok(Key::from_bytes(&crypto::decrypt(item_key, base)?)?),
            None => Ok(base.clone()),
        }
    }
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("email", &self.email)
            .field("items", &self.ciphers.len())
            .finish_non_exhaustive()
    }
}

fn parse<T: DeserializeOwned>(body: &[u8], what: &str) -> Result<T, Error> {
    serde_json::from_slice(body)
        .map_err(|e| Error::Protocol(format!("{what}: {}", api::clean(&e.to_string()))))
}

fn decrypt_text(enc_string: &str, key: &Key) -> Result<String, Error> {
    let mut plain = crypto::decrypt(enc_string, key)?;
    String::from_utf8(std::mem::take(&mut *plain)).map_err(|e| {
        drop(Zeroizing::new(e.into_bytes()));
        Error::Protocol("a decrypted value is not UTF-8".into())
    })
}

fn decrypt_secret(enc_string: Option<&str>, key: &Key) -> Result<Secret, Error> {
    let text = enc_string.map(|e| decrypt_text(e, key)).transpose()?;
    Ok(Secret::new(text.unwrap_or_default()))
}

fn decrypt_uris(login: &CipherLogin, key: &Key) -> Result<Vec<String>, Error> {
    login
        .uris
        .iter()
        .flatten()
        .filter_map(|uri| uri.uri.as_deref())
        .map(|uri| decrypt_text(uri, key))
        .collect()
}

// Passkey binaries are stored as base64url text, padded or not.
fn decrypt_base64url(enc_string: &str, key: &Key) -> Result<Zeroizing<Vec<u8>>, Error> {
    let text = crypto::decrypt(enc_string, key)?;

    URL_SAFE_NO_PAD_INDIFFERENT
        .decode(&*text)
        .map(Zeroizing::new)
        .map_err(|_| Error::Protocol("a passkey value is not base64url".into()))
}

fn required(enc_string: &Option<String>) -> Result<&str, Error> {
    enc_string
        .as_deref()
        .ok_or_else(|| Error::Protocol("a passkey misses a required field".into()))
}

fn credential_id(text: &str) -> Result<Vec<u8>, Error> {
    let malformed = || Error::Protocol("a passkey credential id is neither a GUID nor b64.".into());
    if let Some(encoded) = text.strip_prefix(CREDENTIAL_ID_B64_PREFIX) {
        return URL_SAFE_NO_PAD_INDIFFERENT
            .decode(encoded)
            .map_err(|_| malformed());
    }

    let digits = text
        .chars()
        .filter(|c| *c != '-')
        .map(|c| c.to_digit(16).and_then(|digit| u8::try_from(digit).ok()))
        .collect::<Option<Vec<u8>>>()
        .filter(|digits| digits.len() == GUID_HEX_DIGITS)
        .ok_or_else(malformed)?;

    Ok(digits
        .chunks_exact(2)
        .map(|pair| pair.iter().fold(0, |byte, digit| (byte << 4) | digit))
        .collect())
}

#[cfg(test)]
mod tests;
