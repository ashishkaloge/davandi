//! The brand that each account belongs to, in the user's own words. It helps to pick the accounts
//! for a post. It never allows or refuses one.
use crate::accounts;
use anyhow::{Result, ensure};
use davandi_history::db::Db;
use davandi_posting::platforms::Shown;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Change {
    account: String,
    brand: String,
}

fn key(account: &str) -> String {
    format!("brand_{account}")
}

impl Change {
    pub fn save(self, db: &Db) -> Result<()> {
        db.all_or_nothing(|db| {
            let all = accounts::destinations(db)?;
            let known = |a: &Shown| !a.account.key.is_empty() && a.account.key == self.account;
            ensure!(
                all.values().flatten().any(known),
                "Choose a connected account."
            );
            let words: Vec<_> = self.brand.split_whitespace().collect();
            let brand = words.join(" ");
            ensure!(
                brand.chars().count() <= 40,
                "Write the brand in up to 40 characters."
            );
            db.set_meta(&key(&self.account), Some(&*brand).filter(|b| !b.is_empty()))
        })
    }
}

/// MCP passes only the accounts assigned to the requesting profile.
pub fn for_accounts(
    db: &Db,
    accounts: &BTreeMap<String, Vec<Shown>>,
) -> Result<BTreeMap<String, String>> {
    let mut brands = BTreeMap::new();
    for Shown { account, .. } in accounts.values().flatten() {
        if let Some(brand) = db.meta(&key(&account.key))? {
            brands.insert(account.key.clone(), brand);
        }
    }
    Ok(brands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brand_is_tidied_and_stays_with_its_account() -> Result<()> {
        let db = Db::in_memory();
        db.set_meta(
            "post_threads_account",
            Some(r#"{"key":"one","name":"Test"}"#),
        )?;
        let save = |account: &str, brand: &str| {
            let (account, brand) = (account.into(), brand.into());
            Change { account, brand }.save(&db)
        };
        save("one", "  Asha   Studio ")?;
        assert!(save("two", "Asha Studio").is_err());
        assert!(save("", "Asha Studio").is_err());
        assert!(save("one", &"é".repeat(41)).is_err());
        save("one", &"é".repeat(40))?;
        save("one", "Asha Studio")?;
        let all = accounts::destinations(&db)?;
        assert_eq!(for_accounts(&db, &all)?["one"], "Asha Studio");
        assert!(for_accounts(&db, &BTreeMap::new())?.is_empty());
        save("one", " ")?;
        assert!(for_accounts(&db, &all)?.is_empty());
        Ok(())
    }
}
