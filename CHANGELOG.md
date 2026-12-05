# Changelog

All notable changes to `package-toolkit-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- CI runs the doctests (`cargo test --doc`), which `llvm-cov` skips.
- `reference::parse_int_key`, `RefKey::as_int` and `ModelRef::int_key`: an integer host key from text only in
  its canonical form (no leading zero, sign, whitespace or overflow), so `"05"` never aliases row `5`.
- `database::read_connection` and `database::query_on_read_connection`: the connection a model was read
  from, without the framework's hidden `__connection()`.
- `app::resolve`, `app::ensure_running`, `app::is_running` and `app::NoApplication`: an error instead of a
  panic outside a running application.

### Fixed

- `reference::render` and `render_one` panicked outside a running application; they render the default
  `{id, type}` there now.

## 0.1.0 - Unreleased

### Added

- First release: the Rust twin of [`package-toolkit-for-laravel`](https://github.com/roundly-consulting/package-toolkit-for-laravel) for Laravel Rust 0.2.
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
