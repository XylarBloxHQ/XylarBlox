pub mod catalog;
use crate::{
    Result,
    json::{Value, obj},
};

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn place_id(raw: &str) -> Result<u64> {
    let raw = raw.trim();
    let id = if raw.bytes().all(|b| b.is_ascii_digit()) {
        raw
    } else if let Some(p) = raw
        .strip_prefix("https://www.roblox.com/games/")
        .or_else(|| raw.strip_prefix("https://roblox.com/games/"))
    {
        p.split('/').next().unwrap_or("")
    } else {
        return Err("Enter a positive place ID or an https://www.roblox.com/games/… link".into());
    };
    id.parse::<u64>()
        .ok()
        .filter(|id| *id > 0 && *id <= 9_007_199_254_740_991)
        .ok_or_else(|| "Place ID is invalid or too large".into())
}
pub fn validate_server_id(s: &str) -> Result<()> {
    if s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        Ok(())
    } else {
        Err("Invalid public server ID".into())
    }
}
pub use crate::net::json_request as http;
pub fn lookup(id: u64) -> Result<Value> {
    let universe = http(
        &format!("https://apis.roblox.com/universes/v1/places/{id}/universe"),
        None,
    )?
    .get("universeId")
    .u64()
    .ok_or("Place has no public universe")?;
    let details = http(
        &format!("https://games.roblox.com/v1/games?universeIds={universe}"),
        None,
    )?;
    let g = details
        .get("data")
        .array()
        .first()
        .ok_or("Experience is unavailable")?;
    let mut image = String::new();
    if let Ok(v) = http(
        &format!(
            "https://thumbnails.roblox.com/v1/games/icons?universeIds={universe}&size=512x512&format=Png&isCircular=false"
        ),
        None,
    ) && let Some(v) = v.get("data").array().first()
    {
        let s = v.get("imageUrl").str();
        if approved_image(s) {
            image = s.into();
        }
    }
    Ok(obj([
        ("placeId", id.to_string().into()),
        ("universeId", universe.to_string().into()),
        ("name", g.get("name").clone()),
        ("description", g.get("description").clone()),
        ("playing", g.get("playing").clone()),
        ("creator", g.get("creator").get("name").clone()),
        ("image", image.into()),
    ]))
}
pub fn recommendations(universe: u64) -> Result<Value> {
    let v = http(
        &format!(
            "https://games.roblox.com/v1/games/recommendations/game/{universe}?PaginationKey=&MaxRows=12&IsTruncatedResultsEnabled=true"
        ),
        None,
    )?;
    if !matches!(v.get("games"), Value::Array(_)) {
        return Err("Recommendation response has no games collection".into());
    }
    let mut list = vec![];
    for g in v.get("games").array().iter().take(12) {
        let id = g
            .get("placeId")
            .u64()
            .ok_or("Related experience has no place ID")?;
        let universe = g
            .get("universeId")
            .u64()
            .ok_or("Related experience has no universe ID")?;
        if id == 0 || universe == 0 {
            continue;
        }
        list.push(obj([
            ("placeId", id.to_string().into()),
            ("universeId", universe.to_string().into()),
            ("name", g.get("name").clone()),
            ("creator", g.get("creatorName").clone()),
            ("description", g.get("gameDescription").clone()),
            ("playing", g.get("playerCount").clone()),
            ("image", "".into()),
        ]));
    }
    if !list.is_empty() {
        let ids = list
            .iter()
            .map(|g| g.get("universeId").str())
            .collect::<Vec<_>>()
            .join(",");
        if let Ok(images) = http(
            &format!(
                "https://thumbnails.roblox.com/v1/games/icons?universeIds={ids}&size=512x512&format=Png&isCircular=false"
            ),
            None,
        ) {
            for g in &mut list {
                if let Some(image) = images
                    .get("data")
                    .array()
                    .iter()
                    .find(|i| i.get("targetId").text() == g.get("universeId").str())
                {
                    let url = image.get("imageUrl").str();
                    if approved_image(url) {
                        g.set("image", url);
                    }
                }
            }
        }
    }
    Ok(Value::Array(list))
}
pub fn approved_image(url: &str) -> bool {
    url.starts_with("https://")
        && url.split('/').nth(2).is_some_and(|h| {
            h.ends_with(".rbxcdn.com")
                && h.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        })
}
pub fn servers(id: u64) -> Result<Value> {
    let v = http(
        &format!(
            "https://games.roblox.com/v1/games/{id}/servers/Public?sortOrder=Asc&limit=100&excludeFullGames=true"
        ),
        None,
    )?;
    let mut list: Vec<_> = v
        .get("data")
        .array()
        .iter()
        .filter(|x| validate_server_id(x.get("id").str()).is_ok())
        .map(|s| {
            obj([
                ("id", s.get("id").clone()),
                ("playing", s.get("playing").clone()),
                ("maxPlayers", s.get("maxPlayers").clone()),
                ("ping", s.get("ping").clone()),
                ("fps", s.get("fps").clone()),
            ])
        })
        .collect();
    list.sort_by_key(|s| s.get("ping").u64().unwrap_or(u64::MAX));
    Ok(Value::Array(list))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_cannot_inject_commands_or_parameters() {
        for s in [
            "0",
            "-1",
            "1&x=2",
            "https://evil.com/games/123",
            "https://www.roblox.com.evil/games/123",
            "1;echo test",
        ] {
            assert!(place_id(s).is_err(), "{s}");
        }
        assert_eq!(
            place_id("https://www.roblox.com/games/1818/Game").unwrap(),
            1818
        );
        assert_eq!(encode("a&b c"), "a%26b%20c");
    }
}
