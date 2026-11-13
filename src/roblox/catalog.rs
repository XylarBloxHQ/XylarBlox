use super::{encode, http};
use crate::{
    Result,
    json::{Value, obj},
};

pub fn search(keyword: &str, sort: u64, category: u64, cursor: &str) -> Result<Value> {
    if keyword.len() > 100
        || keyword.chars().any(char::is_control)
        || sort > 5
        || category > 7
        || cursor.len() > 2048
    {
        return Err("Invalid catalog filters".into());
    }
    let url = format!(
        "https://catalog.roblox.com/v2/search/items/details?Keyword={}&SortType={sort}&CategoryFilter={category}&limit=28&cursor={}",
        encode(keyword),
        encode(cursor)
    );
    normalize(&http(&url, None)?)
}
pub fn normalize(v: &Value) -> Result<Value> {
    if !matches!(v.get("data"), Value::Array(_)) {
        return Err("Catalog response has no results collection".into());
    }
    let mut items = vec![];
    for item in v.get("data").array().iter().take(120) {
        let id = item
            .get("id")
            .u64()
            .ok_or("Catalog item has no numeric ID")?;
        if id == 0 {
            return Err("Catalog returned an invalid item ID".into());
        }
        let kind = match item.get("itemType").text().as_str() {
            "1" | "Asset" => "Asset",
            "2" | "Bundle" => "Bundle",
            _ => continue,
        };
        let price = item
            .get("price")
            .u64()
            .or_else(|| item.get("lowestPrice").u64());
        items.push(obj([
            ("id", id.to_string().into()),
            ("kind", kind.into()),
            ("name", item.get("name").clone()),
            ("creator", item.get("creatorName").clone()),
            ("price", price.map(Value::from).unwrap_or(Value::Null)),
            ("favoriteCount", item.get("favoriteCount").clone()),
        ]));
    }
    let cursor = v.get("nextPageCursor").str();
    if cursor.len() > 2048 {
        return Err("Catalog cursor is too long".into());
    }
    Ok(obj([
        ("items", Value::Array(items)),
        ("next", cursor.into()),
    ]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_catalog_items_and_retains_large_ids() {
        let v=crate::json::parse(r#"{"data":[{"id":9007199254740991,"itemType":"Asset","name":"A","creatorName":"B","price":0}],"nextPageCursor":"next"}"#).unwrap();
        let result = normalize(&v).unwrap();
        assert_eq!(
            result.get("items").array()[0].get("id").str(),
            "9007199254740991"
        );
        assert_eq!(result.get("items").array()[0].get("price").u64(), Some(0));
        assert!(normalize(&obj([])).is_err());
    }
}
