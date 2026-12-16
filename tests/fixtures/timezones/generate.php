<?php

// Writes src/timezones.txt: the zone names PHP accepts, `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`
// (what Laravel's `timezone` rule checks, case-sensitively), one per line, in PHP's order. The first
// lines record the PHP and timezonedb versions. Never edit src/timezones.txt by hand; run:
//
//   php tests/fixtures/timezones/generate.php
//
// tests/timezone.rs checks the list's shape; regenerate it when PHP's timezonedb moves on.

$identifiers = DateTimeZone::listIdentifiers(DateTimeZone::ALL);

$lines = [
    '# DateTimeZone::listIdentifiers(DateTimeZone::ALL), exported by tests/fixtures/timezones/generate.php.',
    '# PHP '.PHP_VERSION.', timezonedb '.timezone_version_get().', '.count($identifiers).' identifiers.',
    ...$identifiers,
];

file_put_contents(__DIR__.'/../../../src/timezones.txt', implode("\n", $lines)."\n");
