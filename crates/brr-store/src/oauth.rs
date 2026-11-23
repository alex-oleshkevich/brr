use brr_core::{Error, model::OauthGrant};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{Json, internal, json_col, query};

const GRANT_TABLE: &str = "oauth_grant";
const KIND_ACCESS: &str = "access";
const KIND_REFRESH: &str = "refresh";
const UNGRANTED_CLIENT_MAX_AGE_MS: i64 = 24 * 60 * 60 * 1000;
// A client that lost the answer to its refresh may retry with the same token for this long.
pub const REFRESH_REUSE_GRACE_MS: i64 = 60_000;

pub struct Client {
    pub id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
}

pub struct Code {
    pub client_id: String,
    pub redirect_uri: String,
    pub challenge: String,
    pub resource: String,
}

fn decode_grant(row: &Row) -> rusqlite::Result<OauthGrant> {
    Ok(OauthGrant {
        id: row.get("id")?,
        client_name: row.get("name")?,
        redirect_host: row.get("redirect_host")?,
        created_at: row.get("created_at")?,
        last_used_at: row.get("last_used_at")?,
    })
}

// False when `max_clients` are registered: nothing is evicted to make room.
pub fn insert_client(
    c: &Connection,
    client: &Client,
    now: i64,
    max_clients: u32,
) -> Result<bool, Error> {
    let count: u32 = c
        .query_row("SELECT count(*) FROM oauth_client", [], |row| row.get(0))
        .map_err(internal)?;
    if count >= max_clients {
        return Ok(false);
    }

    c.execute(
        "INSERT INTO oauth_client (id, name, redirect_uris, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![client.id, client.name, Json(&client.redirect_uris), now],
    )
    .map_err(internal)?;

    Ok(true)
}

pub fn client(c: &Connection, id: &str) -> Result<Option<Client>, Error> {
    c.query_row(
        "SELECT id, name, redirect_uris FROM oauth_client WHERE id = ?1",
        params![id],
        |row| {
            Ok(Client {
                id: row.get("id")?,
                name: row.get("name")?,
                redirect_uris: json_col(row, "redirect_uris")?,
            })
        },
    )
    .optional()
    .map_err(internal)
}

pub fn insert_code(c: &Connection, hash: &str, code: &Code, expires_at: i64) -> Result<(), Error> {
    c.execute(
        "INSERT INTO oauth_code (hash, client_id, redirect_uri, challenge, resource, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            hash,
            code.client_id,
            code.redirect_uri,
            code.challenge,
            code.resource,
            expires_at
        ],
    )
    .map_err(internal)?;

    Ok(())
}

// One statement, so two redemptions of one code cannot both get it.
pub fn take_code(c: &Connection, hash: &str, now: i64) -> Result<Option<Code>, Error> {
    c.query_row(
        "DELETE FROM oauth_code WHERE hash = ?1 AND expires_at > ?2
         RETURNING client_id, redirect_uri, challenge, resource",
        params![hash, now],
        |row| {
            Ok(Code {
                client_id: row.get("client_id")?,
                redirect_uri: row.get("redirect_uri")?,
                challenge: row.get("challenge")?,
                resource: row.get("resource")?,
            })
        },
    )
    .optional()
    .map_err(internal)
}

pub fn insert_grant(
    c: &Connection,
    grant_id: &str,
    client_id: &str,
    resource: &str,
    redirect_host: &str,
    now: i64,
) -> Result<(), Error> {
    c.execute(
        "INSERT INTO oauth_grant (id, client_id, resource, redirect_host, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![grant_id, client_id, resource, redirect_host, now],
    )
    .map_err(internal)?;

    Ok(())
}

pub fn insert_tokens(
    c: &Connection,
    grant_id: &str,
    access: (&str, i64),
    refresh: (&str, i64),
) -> Result<(), Error> {
    for (kind, (hash, expires_at)) in [(KIND_ACCESS, access), (KIND_REFRESH, refresh)] {
        c.execute(
            "INSERT INTO oauth_token (hash, grant_id, kind, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![hash, grant_id, kind, expires_at],
        )
        .map_err(internal)?;
    }

    Ok(())
}

// True when the access token is live and its grant is for `resource`; marks the grant used.
pub fn use_access(c: &Connection, hash: &str, resource: &str, now: i64) -> Result<bool, Error> {
    let changed = c
        .execute(
            "UPDATE oauth_grant SET last_used_at = ?3
             WHERE resource = ?2 AND id =
                 (SELECT grant_id FROM oauth_token WHERE hash = ?1 AND kind = 'access' AND expires_at > ?3)",
            params![hash, resource, now],
        )
        .map_err(internal)?;

    Ok(changed > 0)
}

// The grant id when the refresh token may be used; a token reused after the grace period
// revokes its grant, since one of the two users stole it.
pub fn use_refresh(
    c: &Connection,
    hash: &str,
    client_id: &str,
    now: i64,
) -> Result<Option<String>, Error> {
    let grant_id: Option<String> = c
        .query_row(
            "UPDATE oauth_token SET used_at = coalesce(used_at, ?3)
             WHERE hash = ?1 AND kind = 'refresh' AND expires_at > ?3
               AND (used_at IS NULL OR used_at > ?3 - ?4)
               AND grant_id IN (SELECT id FROM oauth_grant WHERE client_id = ?2)
             RETURNING grant_id",
            params![hash, client_id, now, REFRESH_REUSE_GRACE_MS],
            |row| row.get(0),
        )
        .optional()
        .map_err(internal)?;
    if grant_id.is_some() {
        return Ok(grant_id);
    }

    c.execute(
        "DELETE FROM oauth_grant WHERE id IN
             (SELECT grant_id FROM oauth_token WHERE hash = ?1 AND kind = 'refresh' AND used_at <= ?2 - ?3)",
        params![hash, now, REFRESH_REUSE_GRACE_MS],
    )
    .map_err(internal)?;

    Ok(None)
}

pub fn grants(c: &Connection) -> Result<Vec<OauthGrant>, Error> {
    query(
        c,
        GRANT_TABLE,
        "SELECT g.id, c.name, g.redirect_host, g.created_at, g.last_used_at
         FROM oauth_grant g JOIN oauth_client c ON c.id = g.client_id
         ORDER BY g.created_at DESC, g.id DESC",
        [],
        decode_grant,
    )
}

// Revoking deletes the grant; its tokens go with it.
pub fn revoke(c: &Connection, grant_id: &str) -> Result<u32, Error> {
    let deleted = c
        .execute("DELETE FROM oauth_grant WHERE id = ?1", params![grant_id])
        .map_err(internal)?;

    u32::try_from(deleted).map_err(internal)
}

pub fn revoke_all(c: &Connection) -> Result<u32, Error> {
    let deleted = c.execute("DELETE FROM oauth_grant", []).map_err(internal)?;

    u32::try_from(deleted).map_err(internal)
}

// Records the operator key's fingerprint; on a new key every grant, token and code goes, since
// rotation must cut off anyone who had the old key. Returns the revoked grants on a rotation.
pub fn rotate(c: &mut Connection, fingerprint: &str) -> Result<Option<u32>, Error> {
    let tx = c.transaction().map_err(internal)?;
    let stored: Option<String> = tx
        .query_row(
            "SELECT fingerprint FROM oauth_key WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(internal)?;
    tx.execute(
        "INSERT INTO oauth_key (id, fingerprint) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET fingerprint = excluded.fingerprint",
        params![fingerprint],
    )
    .map_err(internal)?;

    let rotated = match stored {
        Some(old) if old != fingerprint => {
            tx.execute("DELETE FROM oauth_token", [])
                .map_err(internal)?;
            tx.execute("DELETE FROM oauth_code", []).map_err(internal)?;
            let grants = tx
                .execute("DELETE FROM oauth_grant", [])
                .map_err(internal)?;

            Some(u32::try_from(grants).map_err(internal)?)
        }
        _ => None,
    };
    tx.commit().map_err(internal)?;

    Ok(rotated)
}

// Expired codes and tokens, grants left without a token, and clients that never got a grant.
pub fn sweep(c: &Connection, now: i64) -> Result<u32, Error> {
    let mut deleted = 0;

    for (sql, at) in [
        ("DELETE FROM oauth_code WHERE expires_at <= ?1", now),
        ("DELETE FROM oauth_token WHERE expires_at <= ?1", now),
        (
            "DELETE FROM oauth_grant WHERE created_at <= ?1
               AND id NOT IN (SELECT grant_id FROM oauth_token)",
            now,
        ),
        (
            "DELETE FROM oauth_client WHERE created_at <= ?1
               AND id NOT IN (SELECT client_id FROM oauth_grant)",
            now - UNGRANTED_CLIENT_MAX_AGE_MS,
        ),
    ] {
        deleted += c.execute(sql, params![at]).map_err(internal)?;
    }

    u32::try_from(deleted).map_err(internal)
}
