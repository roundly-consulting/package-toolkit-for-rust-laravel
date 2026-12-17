<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/package-toolkit-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=package-toolkit-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/package-toolkit-for-rust-laravel/main/art/hero.png" alt="Package Toolkit for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/package-toolkit-for-rust-laravel"><img src="https://img.shields.io/crates/v/package-toolkit-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/package-toolkit-for-rust-laravel"><img src="https://img.shields.io/docsrs/package-toolkit-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/package-toolkit-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/package-toolkit-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/package-toolkit-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/package-toolkit-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=package-toolkit-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Package Toolkit for Rust Laravel

The building blocks every Roundly package for Laravel Rust shares: translations with `en` and `sk`
files and a per-request locale (Laravel Rust has no localization yet), configuration values that
stop the app on a bad setting, secrets that never print, and references to any host model that
render as `{id, type}`, never a type name.

## Installation

Requires Rust 1.99 and Laravel Rust 0.4.

```bash
cargo add package-toolkit-for-rust-laravel
```

A package that works with models enables the `database` feature.
## Usage

Give your package translations in `en` and `sk`, a request locale, and configuration that fails
loudly. Register them from your service provider:

```rust
use laravel::config::{Config, Env, Section};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use package_toolkit_for_rust_laravel::config::{Ranged, Secret};
use package_toolkit_for_rust_laravel::{reference, translation};

// resources/lang/en/messages.json: {"posted": "Comment by :name was posted."}
// resources/lang/sk/messages.json: {"posted": "Komentár od :name bol pridaný."}
static LANG: laravel::embed::Embedded = laravel::embed!("resources/lang");

#[derive(Clone, Section)]
pub struct CommentsConfig {
    #[env("COMMENTS_PER_PAGE", default = "20")]
    pub per_page: Ranged<1, 100>, // `COMMENTS_PER_PAGE=500` stops the app at boot
    #[env("COMMENTS_AKISMET_KEY")]
    pub akismet_key: Option<Secret>, // never printed
}

pub struct CommentsServiceProvider;

impl ServiceProvider for CommentsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        translation::register("comments", &LANG);
        reference::register_default(app); // renders host models as {id, type}
    }
}

// Anywhere in a request, job or command:
let message = translation::trans_with("comments::messages.posted", &[("name", "Ada")]);
```

The application picks the locale per request with the bundled middleware:
`web.append(package_toolkit_for_rust_laravel::locale::set_locale_from_request)`.

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/package-toolkit-for-rust-laravel](https://roundly-consulting.com/open-source/docs/package-toolkit-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=package-toolkit-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=package-toolkit-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=package-toolkit-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
