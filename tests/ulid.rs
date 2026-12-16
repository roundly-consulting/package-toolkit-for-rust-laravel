//! Q28: ULIDs bind lower case, the spelling PHP's `HasUlids` stores, so a crate finds the rows PHP
//! wrote. Laravel Rust's own `Ulid` binds upper case and misses them on PostgreSQL and SQLite.

#[cfg(feature = "database")]
mod common;

use laravel::str::Ulid;
use package_toolkit_for_rust_laravel::reference::RefKey;
use package_toolkit_for_rust_laravel::ulid::{self, InvalidUlid, LowerUlid};
use serde_json::json;

const UPPER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
const LOWER: &str = "01arz3ndektsv4rrffq69g5fav";

#[test]
fn it_prints_and_serializes_lower_case() {
    let id: LowerUlid = UPPER.parse().unwrap();
    assert_eq!(id.to_string(), LOWER);
    assert_eq!(serde_json::to_value(id).unwrap(), json!(LOWER));
    assert_eq!(RefKey::from(id), RefKey::String(LOWER.to_owned()));
    assert_eq!(ulid::to_lower(id.ulid()), LOWER);
    assert_eq!(Ulid::from(id).to_string(), UPPER);
    assert_eq!(LowerUlid::from(Ulid::from(id)), id);
}

#[test]
fn it_reads_either_case_but_never_mixed() {
    let upper: LowerUlid = UPPER.parse().unwrap();
    let lower: LowerUlid = LOWER.parse().unwrap();
    assert_eq!(upper, lower);
    assert_eq!(serde_json::from_value::<LowerUlid>(json!(UPPER)).unwrap(), lower);

    for text in [
        "01Arz3ndektsv4rrffq69g5fav",
        "01arz3ndektsv4rrffq69g5fa",
        "01arz3ndektsv4rrffq69g5fav0",
        " 01arz3ndektsv4rrffq69g5fav",
        "8zzzzzzzzzzzzzzzzzzzzzzzzz",
        "01arz3ndektsv4rrffq69g5fau",
        "",
    ] {
        let error: InvalidUlid = text.parse::<LowerUlid>().unwrap_err();
        assert_eq!(error.text(), text);
        assert_eq!(ulid::canonical(text), None, "{text:?}");
    }
    assert!(serde_json::from_value::<LowerUlid>(json!("01Arz3ndektsv4rrffq69g5fav")).is_err());
    assert_eq!(ulid::canonical(UPPER).as_deref(), Some(LOWER));
}

#[test]
fn it_orders_by_time_like_the_ulid_it_wraps() {
    let earlier = LowerUlid::from(Ulid::from_parts(1_000, 5));
    let later = LowerUlid::from(Ulid::from_parts(2_000, 1));
    assert!(earlier < later);
    // The lower-case text sorts the same way, so a keyset walk on the column follows time.
    assert!(earlier.to_string() < later.to_string());
    assert_ne!(LowerUlid::generate(), LowerUlid::generate());
}

#[cfg(feature = "database")]
mod database {
    use laravel::db;
    use laravel::model::{create, model};
    use laravel::str::Ulid;
    use laravel::testing::prelude::*;
    use package_toolkit_for_rust_laravel::ulid::LowerUlid;

    use super::common;

    /// The fleet's `ulid-keys` builds after Q28.
    #[model(table = "tokens")]
    struct Token {
        id: LowerUlid,
        owner_id: Option<LowerUlid>,
        name: String,
    }

    /// The same table, keyed by Laravel Rust's own `Ulid` (the fleet before Q28).
    #[model(table = "tokens")]
    struct UpperToken {
        id: Ulid,
        owner_id: Option<Ulid>,
        name: String,
    }

    /// A row as PHP's `HasUlids` writes it.
    async fn php_row(id: &str, owner: &str) -> laravel::Result<()> {
        db::query!("INSERT INTO tokens (id, owner_id, name) VALUES ({id}, {owner}, 'php')")
            .insert()
            .await?;
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn finds_the_rows_php_wrote(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let id = LowerUlid::generate();
        let owner = LowerUlid::generate();
        php_row(&id.to_string(), &owner.to_string()).await?;

        let found = Token::query().filter(Token::id.eq(id)).first().await?;
        assert_eq!(found.as_ref().map(|token| token.id), Some(id));
        assert_eq!(found.and_then(|token| token.owner_id), Some(owner));
        assert_eq!(Token::query().filter(Token::id.is_in([id])).count().await?, 1);
        assert_eq!(Token::query().filter(Token::owner_id.eq(owner)).count().await?, 1);
        assert!(Token::find(id).await?.is_some());

        // Laravel Rust's `Ulid` binds upper case: on PostgreSQL and SQLite it misses PHP's row.
        // MySQL's default collation ignores case, so it matches there.
        let upper = UpperToken::find(id.ulid()).await?;
        assert_eq!(upper.is_some(), common::engine() == "mysql");
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn writes_lower_case_keys(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let owner = LowerUlid::generate();
        let token = create!(Token {
            owner_id: Some(owner),
            name: "rust"
        })
        .await?;

        let stored: Option<String> = db::query!("SELECT id FROM tokens WHERE name = 'rust'").scalar().await?;
        assert_eq!(stored, Some(token.id.to_string()));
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
        let old = create!(UpperToken { name: "old" }).await?;
        let read = Token::query().filter(Token::name.eq("old")).first().await?;
        assert_eq!(read.map(|token| token.id), Some(LowerUlid::from(old.id)));
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn a_keyset_walk_follows_time(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let ids: Vec<LowerUlid> = [1_000_u64, 2_000, 3_000]
            .iter()
            .map(|millis| LowerUlid::from(Ulid::from_parts(*millis, 7)))
            .collect();
        for id in ids.iter().rev() {
            php_row(&id.to_string(), &id.to_string()).await?;
        }

        let mut walked = Vec::new();
        let mut cursor: Option<LowerUlid> = None;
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
