<?php

// Writes the zone-name lists PHP accepts, one name per line, in PHP's order. The first lines record
// the PHP and timezonedb versions. Never edit the lists by hand; run:
//
//   php tests/fixtures/timezones/generate.php
//
// - src/timezones.txt: `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`, what Laravel's
//   `timezone` rule checks by default (case-sensitively).
// - src/timezones_bc.txt: `DateTimeZone::listIdentifiers(DateTimeZone::ALL_WITH_BC)`, the same plus
//   the backward-compatible links (`US/Eastern`, `Europe/Kiev`), the rule's `all_with_bc` group.
//
// tests/timezone.rs checks both lists' shape; regenerate them when PHP's timezonedb moves on.

$lists = [
    'timezones.txt' => ['ALL', DateTimeZone::ALL],
    'timezones_bc.txt' => ['ALL_WITH_BC', DateTimeZone::ALL_WITH_BC],
];

foreach ($lists as $file => [$name, $group]) {
    $identifiers = DateTimeZone::listIdentifiers($group);

    $lines = [
        "# DateTimeZone::listIdentifiers(DateTimeZone::{$name}), exported by tests/fixtures/timezones/generate.php.",
        '# PHP '.PHP_VERSION.', timezonedb '.timezone_version_get().', '.count($identifiers).' identifiers.',
        ...$identifiers,
    ];

    file_put_contents(__DIR__.'/../../../src/'.$file, implode("\n", $lines)."\n");
}
