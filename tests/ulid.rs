//! Q28: ULIDs bind lower case, the spelling PHP's `HasUlids` stores, so a crate finds the rows PHP
//! wrote. Laravel Rust 0.4's own `Ulid` does it; these tests pin what the fleet relies on, plus the
//! toolkit's `nil` and `parse_one_case`.

#[cfg(feature = "database")]
mod common;

use laravel::str::Ulid;
use package_toolkit_for_rust_laravel::reference::RefKey;
use package_toolkit_for_rust_laravel::ulid;
use serde_json::json;

const UPPER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
const LOWER: &str = "01arz3ndektsv4rrffq69g5fav";

fn from_parts(millis: u64, random: u128) -> Ulid {
    Ulid::from(::ulid::Ulid::from_parts(millis, random))
}

#[test]
fn it_prints_and_serializes_lower_case() {
    let id: Ulid = UPPER.parse().unwrap();
    assert_eq!(id.to_string(), LOWER);
    assert_eq!(serde_json::to_value(id).unwrap(), json!(LOWER));
    assert_eq!(RefKey::from(id), RefKey::String(LOWER.to_owned()));
    assert_eq!(ulid::Ulid::from(::ulid::Ulid::from(id)), id);
}

#[test]
fn it_reads_either_case() {
    let upper: Ulid = UPPER.parse().unwrap();
    let lower: Ulid = LOWER.parse().unwrap();
    assert_eq!(upper, lower);
    assert_eq!(serde_json::from_value::<Ulid>(json!(UPPER)).unwrap(), lower);
    assert_eq!(ulid::parse_one_case(UPPER), Some(lower));
    assert_eq!(ulid::parse_one_case(LOWER), Some(lower));
}

#[test]
fn parse_one_case_refuses_mixed_case_and_non_ulids() {
    // The framework reads mixed case; the strict parser doesn't.
    assert!("01Arz3ndektsv4rrffq69g5fav".parse::<Ulid>().is_ok());
    for text in [
        "01Arz3ndektsv4rrffq69g5fav",
        "01arz3ndektsv4rrffq69g5fa",
        "01arz3ndektsv4rrffq69g5fav0",
        " 01arz3ndektsv4rrffq69g5fav",
        "8zzzzzzzzzzzzzzzzzzzzzzzzz",
        "01arz3ndektsv4rrffq69g5fau",
        "",
    ] {
        assert_eq!(ulid::parse_one_case(text), None, "{text:?}");
    }
}

#[test]
fn nil_is_the_all_zero_ulid() {
    assert_eq!(ulid::nil().to_string(), "0".repeat(26));
    assert_eq!(ulid::nil(), from_parts(0, 0));
    assert!(ulid::nil() < laravel::str::ulid());
}

#[test]
fn it_orders_by_time() {
    let earlier = from_parts(1_000, 5);
    let later = from_parts(2_000, 1);
    assert!(earlier < later);
    // The lower-case text sorts the same way, so a keyset walk on the column follows time.
    assert!(earlier.to_string() < later.to_string());
    assert_ne!(laravel::str::ulid(), laravel::str::ulid());
}

#[cfg(feature = "database")]
mod database {
    use laravel::db;
    use laravel::model::{create, model};
    use laravel::str::Ulid;
    use laravel::testing::prelude::*;

    use super::{common, from_parts};

    /// A `ulid-keys` build's model.
    #[model(table = "tokens")]
    struct Token {
        id: Ulid,
        owner_id: Option<Ulid>,
        name: String,
    }

    /// A row as PHP's `HasUlids` writes it, or as an upper-case build wrote it.
    async fn raw_row(id: &str, owner: &str, name: &str) -> laravel::Result<()> {
        db::query!("INSERT INTO tokens (id, owner_id, name) VALUES ({id}, {owner}, {name})")
            .insert()
            .await?;
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn finds_the_rows_php_wrote(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let id = laravel::str::ulid();
        let owner = laravel::str::ulid();
        raw_row(&id.to_string(), &owner.to_string(), "php").await?;

        let found = Token::query().filter(Token::id.eq(id)).first().await?;
        assert_eq!(found.as_ref().map(|token| token.id), Some(id));
        assert_eq!(found.and_then(|token| token.owner_id), Some(owner));
        assert_eq!(Token::query().filter(Token::id.is_in([id])).count().await?, 1);
        assert_eq!(Token::query().filter(Token::owner_id.eq(owner)).count().await?, 1);
        assert!(Token::find(id).await?.is_some());
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn writes_lower_case_keys(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let owner = laravel::str::ulid();
        let token = create!(Token {
            owner_id: Some(owner),
            name: "rust"
        })
        .await?;

        let stored: Option<String> = db::query!("SELECT id FROM tokens WHERE name = 'rust'").scalar().await?;
        assert_eq!(stored, Some(token.id.to_string()));
        assert_eq!(stored.as_deref().map(str::to_ascii_lowercase), stored);
        let stored_owner: Option<String> = db::query!("SELECT owner_id FROM tokens WHERE name = 'rust'")
            .scalar()
            .await?;
        assert_eq!(stored_owner, Some(owner.to_string()));
        assert_eq!(stored_owner.as_deref().map(str::to_ascii_lowercase), stored_owner);
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn reads_rows_an_upper_case_build_wrote(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let id = laravel::str::ulid();
        let upper = id.to_string().to_ascii_uppercase();
        raw_row(&upper, &upper, "old").await?;

        let read = Token::query().filter(Token::name.eq("old")).first().await?;
        assert_eq!(read.map(|token| token.id), Some(id));
        // The bind is lower case: on PostgreSQL and SQLite it misses the upper-case row until the
        // column is lower-cased. MySQL's default collation ignores case, so it matches there.
        assert_eq!(Token::find(id).await?.is_some(), common::engine() == "mysql");
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn a_keyset_walk_follows_time(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let ids: Vec<Ulid> = [1_000_u64, 2_000, 3_000]
            .iter()
            .map(|millis| from_parts(*millis, 7))
            .collect();
        for id in ids.iter().rev() {
            raw_row(&id.to_string(), &id.to_string(), "php").await?;
        }

        let mut walked = Vec::new();
        let mut cursor: Option<Ulid> = None;
        loop {
            let page = Token::query()
                .when_some(cursor, |query, last| query.filter(Token::id.gt(last)))
                .order_by(Token::id)
                .limit(1)
                .get()
                .await?;
            let Some(token) = page.into_iter().next() else { break };
            assert!(cursor.is_none_or(|last| token.id > last), "the cursor didn't advance");
            cursor = Some(token.id);
            walked.push(token.id);
        }
        assert_eq!(walked, ids);
        Ok(())
    }
}
