# Changelog

All notable changes to `package-toolkit-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`).
- **Breaking:** `ulid::LowerUlid` is gone. Laravel Rust 0.4's `laravel::str::Ulid` displays, serializes,
  binds and stores lower case and parses either case, so use it instead (re-exported as `ulid::Ulid`):
  `LowerUlid` → `Ulid`, `LowerUlid::generate()` → `laravel::str::ulid()`, `id.ulid()` → `id`. The framework type
  also reads mixed case, where `LowerUlid` refused it; `ulid::parse_one_case` keeps the old strictness.
- **Breaking:** `ulid::InvalidUlid`, `ulid::to_lower` (use `id.to_string()`) and `ulid::canonical` (use
  `ulid::parse_one_case(text).map(|id| id.to_string())`) are gone.

### Added

- `ulid::nil()`: the all-zero ULID, for a placeholder or a key that matches no row (`Ulid` has no `Default`).
- `ulid::parse_one_case()`: a ULID spelled all upper or all lower case; mixed case is refused.

## 0.1.0 - 2026-12-16

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`). `lock::transaction` / `lock::transaction_on` take 0.3's
  `Transaction` / `Connection` (were `AnyTransaction` / `AnyConnection`); `LowerUlid` decodes from `Row`.

### Added

- CI runs the doctests (`cargo test --doc`), which `llvm-cov` skips.
- `reference::parse_int_key`, `RefKey::as_int` and `ModelRef::int_key`: an integer host key from text only in
  its canonical form (no leading zero, sign, whitespace or overflow), so `"05"` never aliases row `5`.
- `database::read_connection` and `database::query_on_read_connection`: the connection a model was read
  from, without the framework's hidden `__connection()`.
- `app::resolve`, `app::ensure_running`, `app::is_running` and `app::NoApplication`: an error instead of a
  panic outside a running application.
- `locale::scoped()`: the locale of the innermost `locale::using` callback, so a later lookup (a future polled
  after the callback) can still honour it.
- `ulid::LowerUlid`: a ULID that binds, prints and serializes lower case (PHP's `HasUlids` spelling) and reads
  either case, so a crate's `eq` / `is_in` / `find` find the rows PHP wrote. Mixed case and an overflowing first
  character (`8ZZ…`, which Laravel Rust's `Ulid` silently aliases to `0ZZ…`) are refused. Plus `ulid::to_lower`
  and `ulid::canonical` for raw SQL and text keys, and `RefKey: From<LowerUlid>` (Q28).
- `database::SoftDeletable`: the host-model soft-delete hook (`const DELETED_AT`), with `not_trashed`,
  `without_trashed`, `query_without_trashed` and `is_trashed`, so a trashed host row is hidden where PHP's
  `SoftDeletes` scope hides it (Q25).
- `lock::transaction` / `transaction_on`: a transaction holding an advisory lock on a `(type, id)` reference
  (`pg_advisory_xact_lock` on PostgreSQL, `GET_LOCK` on a session of its own on MySQL/MariaDB, none on SQLite),
  with `lock::LockNotGranted` (503) when MySQL's wait times out (Q36).
- `timezone::get_with_bc`: the zone of an `ALL_WITH_BC` name; a link the host's tz database lacks
  resolves from the IANA copy bundled into the binary, never as UTC. `get` falls back the same way.
- `timezone::is_valid_with_bc` / `identifiers_with_bc`: PHP's `listIdentifiers(ALL_WITH_BC)`, the
  `ALL` names plus the backward-compatible links, from PHP's own list.
- `timezone::is_valid` / `get` / `identifiers`: exactly PHP's `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`
  plus `UTC`, from a list exported from PHP (`tests/fixtures/timezones/generate.php`); links such as
  `US/Eastern` and other cases are refused (Q38).
- CI runs the test suite on PostgreSQL and MySQL too.

### Fixed

- `reference::render` and `render_one` panicked outside a running application; they render the default
  `{id, type}` there now.
- `DefaultReference` sent the stored morph type as is, so a class name a PHP twin wrote in a host without a
  morph map (`App\Models\User`) went over the wire. It sends PHP's `class_basename` (`User`) now, via the new
  `reference::class_basename`; a morph alias such as `post` is unchanged.
- `RefKey` had no `From<u64>`/`From<usize>`, so a `u64`-keyed model couldn't build a `ModelRef`. Keys up to
  `i64::MAX` become integer keys; larger ones a string key with the decimal.
- `RefKey::Int(5)` and `RefKey::String("5")` compared and hashed as different keys, so a reference read back from a
  text column never matched `ModelRef::new("post", 5)`. A canonical integer string now equals the integer key
  (`"05"`, `"+5"` and `" 5"` stay distinct); the JSON is unchanged.
- `reference::render` replaced a host renderer whose factory failed with the default `{id, type}` and lost the
  error. It falls back only when no renderer is registered or no application runs.
- `reference::render` and `render_one` accepted a renderer that returned a different number of values than
  references, pairing values with the wrong references. That is a `500` error now.
- Language files named `*.JSON` were parsed (a broken one stopped the boot) but never read. Only `.json` counts.
- `locale::current()` and `locale::fallback()` returned an invalid locale from `APP_LOCALE`,
  `APP_FALLBACK_LOCALE` or a queued job's context. Invalid sources are skipped, down to `en`.

### Added

- First release: the Rust twin of [`package-toolkit-for-laravel`](https://github.com/roundly-consulting/package-toolkit-for-laravel) for Laravel Rust 0.3.
- `translation`: Laravel's `Translator` and `MessageSelector`, pinned against the PHP code: JSON lines
  first and only in the requested locale, `Arr::get` paths (literal dotted keys, list indexes),
  `vendor/` overrides merged like `array_replace_recursive`, single-pass `makeReplacements`, the
  whole plural table, and the key as its own line when nothing matches. Files are read once at
  `register`, which panics on a broken file. `get_in` returns the line without replacements.
- `locale`: `set`/`using` with locale-name validation (`is_valid`); `using` is scoped to its
  callback and restores on panic; `preferred` normalises `-`/`_` and reads `q` case-insensitively;
  settings fall back to the process environment when `configure` wasn't called.
- `reference`: `ModelRef` with a `RefKey` (integer or string key), so UUID/ULID/string keys render.
- `config::Secret` compares in constant time.
- `translation::placeholders` uses the PHP `TranslationsTest` rule `/:([A-Za-z_][A-Za-z0-9_]*)/`:
  case-sensitive (`:name` and `:NAME` differ) and a name may start with `_`.
