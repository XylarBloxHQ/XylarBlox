use crate::{
    Result,
    json::{Value, obj},
    roblox,
};
pub fn lookup(raw: &str) -> Result<Value> {
    let name = raw.trim();
    if name.len() < 3
        || name.len() > 20
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("Roblox usernames use 3–20 letters, digits or underscore".into());
    }
    let response = roblox::http(
        "https://users.roblox.com/v1/usernames/users",
        Some(&obj([
            ("usernames", Value::Array(vec![name.into()])),
            ("excludeBannedUsers", true.into()),
        ])),
    )?;
    let user = response
        .get("data")
        .array()
        .first()
        .ok_or("Username was not found")?;
    let id = user.get("id").u64().ok_or("Invalid user response")?;
    Ok(obj([
        ("id", id.to_string().into()),
        ("username", user.get("name").clone()),
        ("displayName", user.get("displayName").clone()),
        ("profile", format!("xylar-{id}").into()),
    ]))
}
