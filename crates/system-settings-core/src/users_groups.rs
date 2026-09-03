//! Users & Groups — local user inventory with UniqueID >= 500.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalUser {
    pub name: String,
    pub unique_id: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsersGroupsStatus {
    pub users: Vec<LocalUser>,
}

pub fn get() -> Result<UsersGroupsStatus> {
    let names = output("/usr/bin/dscl", &[".", "-list", "/Users"])
        .ok_or(Error::Unsupported("dscl list Users failed"))?;
    let mut users = Vec::new();
    for name in names.lines().map(str::trim).filter(|name| !name.is_empty()) {
        if name.starts_with('_') {
            continue;
        }
        let uid_text = output("/usr/bin/dscl", &[".", "-read", &format!("/Users/{name}"), "UniqueID"])
            .unwrap_or_default();
        let unique_id = uid_text
            .split_whitespace()
            .last()
            .and_then(|value| value.parse().ok())
            .unwrap_or(-1);
        if unique_id >= 500 {
            users.push(LocalUser {
                name: name.to_owned(),
                unique_id,
            });
        }
    }
    users.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(UsersGroupsStatus { users })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "creating/deleting the only user account is withheld",
    ))
}
