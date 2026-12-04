<?php

// Writes expected.json: what Laravel's own Translator and MessageSelector return for every case
// tests/parity.rs runs against the Rust translator. Never edit expected.json by hand; run:
//
//   php tests/fixtures/parity/generate.php <path to a Laravel app or package with vendor/>
//
// The JSON language files next to this script are converted to PHP files in a temporary
// directory, the way `parity.sh --rust --sync` exports them the other way round.

use Illuminate\Filesystem\Filesystem;
use Illuminate\Translation\FileLoader;
use Illuminate\Translation\MessageSelector;
use Illuminate\Translation\Translator;

require ($argv[1] ?? __DIR__.'/../../../../enums-for-laravel').'/vendor/autoload.php';

function export(string $from, string $to): void
{
    $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($from, FilesystemIterator::SKIP_DOTS));
    foreach ($files as $file) {
        $relative = substr($file->getPathname(), strlen($from) + 1);
        $target = $to.'/'.$relative;
        @mkdir(dirname($target), 0777, true);
        if (str_contains($relative, '/')) {
            $lines = json_decode(file_get_contents($file->getPathname()), true, flags: JSON_THROW_ON_ERROR);
            file_put_contents(substr($target, 0, -5).'.php', '<?php return '.var_export($lines, true).';');
        } else {
            copy($file->getPathname(), $target);
        }
    }
}

$tmp = sys_get_temp_dir().'/toolkit-parity-'.getmypid();
export(__DIR__.'/package', "$tmp/package");
export(__DIR__.'/app', "$tmp/app");

$loader = new FileLoader(new Filesystem, "$tmp/app");
$loader->addNamespace('demo', "$tmp/package");
$translator = new Translator($loader, 'en');
$translator->setFallback('en');
$selector = new MessageSelector;

$cases = [];
$add = function (array $case) use (&$cases) { $cases[] = $case; };

$t = fn ($finding, $locale, $key, $replace = []) => $add(['kind' => 'trans', 'finding' => $finding, 'locale' => $locale, 'key' => $key, 'replace' => $replace]);
$c = fn ($finding, $locale, $key, $count, $replace = []) => $add(['kind' => 'choice', 'finding' => $finding, 'locale' => $locale, 'key' => $key, 'count' => $count, 'replace' => $replace]);
$h = fn ($finding, $locale, $key) => $add(['kind' => 'has', 'finding' => $finding, 'locale' => $locale, 'key' => $key]);
$hl = fn ($finding, $locale, $key) => $add(['kind' => 'has_for_locale', 'finding' => $finding, 'locale' => $locale, 'key' => $key]);
$s = fn ($finding, $line, $count, $locale = 'en') => $add(['kind' => 'select', 'finding' => $finding, 'locale' => $locale, 'line' => $line, 'count' => $count]);
$r = fn ($finding, $line, $replace) => $add(['kind' => 'replace', 'finding' => $finding, 'line' => $line, 'replace' => $replace]);

// B2 / A1: one strtr pass; Laravel's ucfirst / upper / plain order for the same needle.
$r('b2', 'Hi :username, your id is :id', [['username', 'evil :id'], ['id', '5']]);
$r('b2', 'Hi :name, order :id', [['name', ':id'], ['id', '42']]);
$r('b2', 'Key :ID', [['ID', 'abc']]);
$r('b2', ':Name :NAME :name', [['name', 'a'], ['Name', 'b']]);
$r('b2', ':a :ab :abc', [['a', 'x'], ['ab', 'y']]);
$r('b2', 'Hello :NAME and :Name', [['name', 'ľudo']]);
$r('b2', ':Name :NAME', [['name', 'ßtraße']]);
$r('b2', ':Name/:Name/:Name/:Name', [['name', 'ǆungla']]);
$r('b2', ':Aa :Bb :Cc :Dd :Ee :Ff', [['aa', 'ﬁne'], ['bb', 'ᾳ'], ['cc', 'ქართ'], ['dd', 'և'], ['ee', 'ŉx'], ['ff', 'ᾷ']]);
$r('b2', ':AA :BB :CC :DD :EE :FF', [['aa', 'ﬁne'], ['bb', 'ᾳ'], ['cc', 'ქართ'], ['dd', 'և'], ['ee', 'ŉx'], ['ff', 'ᾷ']]);
$r('b2', 'At 10:30 :x::x :', [['x', 'y']]);
$r('b2', 'Colons : and :: stay', [['', 'C']]);
$r('b2', ':name', [['name', '']]);
$r('b2', 'Twice :n', [['n', 'first'], ['n', 'second']]);
// Every character whose title case (mb_ucfirst) differs from its upper case.
for ($cp = 0; $cp <= 0xFFFF; $cp++) {
    $char = mb_chr($cp, 'UTF-8');
    if ($char !== false && ($cp < 0xD800 || $cp > 0xDFFF) && mb_ucfirst($char, 'UTF-8') !== mb_strtoupper($char, 'UTF-8')) {
        $r('b2', sprintf('U+%04X :Value', $cp), [['value', $char.'x']]);
    }
}
$t('b2', 'en', 'demo::messages.hi', [['name', ':id'], ['id', '42']]);
$t('b2', 'en', 'demo::messages.id', [['ID', 'abc']]);
$t('b2', 'en', 'demo::messages.shout', [['name', 'ada']]);

// B3 / A2: a missing key still gets replacements and choice selection.
$t('b3', 'en', 'Hello :name', [['name', 'Ada']]);
$t('b3', 'sk', 'demo::messages.nope :name', [['name', 'Ada']]);
$c('b3', 'en', 'One apple|:count apples', 3);
$c('b3', 'en', 'One apple|:count apples', 1);
$c('b3', 'sk', '{0} None|[1,*] :count things', 0);
$c('b3', 'en', 'demo::messages.missing', 2);

// B4 / A4: the plural index table (also pinned for every locale in plural_index below).
$c('b4', 'pt', 'demo::messages.items', 0);
$c('b4', 'pt', 'demo::messages.items', 1);
$c('b4', 'ru', 'demo::messages.items', 1);
$c('b4', 'ru', 'demo::messages.items', 3);
$c('b4', 'ru', 'demo::messages.items', 5);
$c('b4', 'ru', 'demo::messages.items', 21);
$c('b4', 'ja', 'demo::messages.items', 5);
$s('b4', 'one|many', 5, 'ja');
$s('b4', 'one|many', 5, 'xx');
$s('b4', 'one|many', 0, 'fr');
$s('b4', 'one|many', 5, 'pt_BR');
$s('b4', 'one|many', 5, 'pt-BR');

// B6 / A3: MessageSelector's conditions, ranges, [n] and text prefixes.
$s('b6', '{1,3} A few|[4,*] Many', 2);
$s('b6', '[0] none|[1] one|[2,*] many', 0);
$s('b6', '[0] none|[1] one|[2,*] many', 1);
$s('b6', '[0] none|[1] one|[2,*] many', 7);
$s('b6', '[Admin] One user|[Admin] :count users', 5);
$s('b6', '[Admin] One user|[Admin] :count users', 1);
$s('b6', '{brand} one|{brand} many', 5);
$s('b6', '{0} none|{1} one|{5} five', 3);
$s('b6', '{0} none|{1} one|{5} five', 5);
$s('b6', '[1, 5] spaced|other', 3);
$s('b6', '[ 1,5 ] padded|other', 3);
$s('b6', '[*,0] not positive|[1,*] positive', -3);
$s('b6', '[-1,1] near|far', -1);
$s('b6', '[*,*] all|none', 5);
$s('b6', '{?} q|r', 5);
$s('b6', '{} empty|x', 0);
$s('b6', '{1.5} x|y', 1);
$s('b6', '{1.0} one point oh|other', 1);
$s('b6', '[2,*]:count tight', 9);
$s('b6', '  {0}  zero  |other', 0);
$s('b6', "{0}\nnewline|other", 0);
$s('b6', '{1] mixed|other', 1);
$s('b6', '[1,2,3] commas|other', 2);
$s('b6', '[5,1] reversed|other', 3);
$s('b6', 'only', 9);
$s('b6', '', 2);
$s('b6', '|', 2);
$s('b6', 'a| b |c', 2);
$s('b6', "one\t|\tmany ", 2);
$c('b6', 'en', 'demo::messages.range', 2);
$c('b6', 'en', 'demo::messages.exact', 0);
$c('b6', 'en', 'demo::messages.admin', 4);
$c('b6', 'en', 'demo::messages.apples', 0);
$c('b6', 'sk', 'demo::messages.apples', 7);
$c('b6', 'sk', 'demo::messages.items', 3, [['count', 'tri']]);

// B7 / A6: JSON lines are read in the requested locale only; JSON comes first, namespaced keys too.
$t('b7', 'sk', 'Fallback only');
$t('b7', 'en', 'Fallback only');
$t('b7', 'sk', 'Pending');
$h('b7', 'sk', 'Fallback only');
$h('b7', 'en', 'Fallback only');
$hl('b7', 'sk', 'Fallback only');
$c('b7', 'sk', 'Fallback only', 1);
$t('b7', 'en', 'demo::messages.json_ns');
$t('b7', 'sk', 'demo::messages.json_ns');
$t('b7', 'en', 'Empty json');
$t('b7', 'en', 'Zero json');
$h('b7', 'en', 'Empty json');
$t('b7', 'sk', 'Paid');
$t('b7', 'sk', 'app.title');
$t('b7', 'sk', 'app.greeting', [['name', 'Ada']]);
$t('b7', 'sk', 'demo::messages.only_en');
$h('b7', 'sk', 'demo::messages.only_en');
$hl('b7', 'sk', 'demo::messages.only_en');
$t('b7', 'en', 'demo::messages.empty');
$t('b7', 'en', 'nope::messages.welcome');

// A5: literal dotted keys, list indexes, and vendor overrides merged like array_replace_recursive.
$t('a5', 'en', 'demo::messages.a.b');
$t('a5', 'en', 'demo::messages.a.c');
$t('a5', 'en', 'demo::messages.list.0');
$t('a5', 'en', 'demo::messages.list.1');
$t('a5', 'en', 'demo::messages.list.01');
$t('a5', 'en', 'demo::messages.list.2');
$t('a5', 'en', 'demo::messages.nested.deep.line');
$t('a5', 'sk', 'demo::messages.a.b');
$t('a5', 'sk', 'demo::messages.a.c');
$t('a5', 'sk', 'demo::messages.x.y');
$t('a5', 'sk', 'demo::messages.list.0');
$t('a5', 'sk', 'demo::messages.list.1');
$t('a5', 'sk', 'demo::messages.mixed.0');
$t('a5', 'sk', 'demo::messages.mixed.1');
$t('a5', 'sk', 'demo::messages.mixed.x');
$t('a5', 'sk', 'demo::messages.grow.0');
$t('a5', 'sk', 'demo::messages.grow.2');
$t('a5', 'sk', 'demo::messages.nested');
$t('a5', 'sk', 'demo::messages.nested.deep.line');
$t('a5', 'sk', 'demo::messages.welcome', [['name', 'Ada']]);
$t('a5', 'de', 'demo::messages.welcome', [['name', 'Ada']]);
$t('a5', 'de', 'demo::messages.items');
$h('a5', 'en', 'demo::messages.list.0');

$expected = [];
foreach ($cases as $case) {
    $replace = [];
    foreach ($case['replace'] ?? [] as [$name, $value]) {
        $replace[$name] = $value;
    }
    $case['expected'] = match ($case['kind']) {
        'trans' => $translator->get($case['key'], $replace, $case['locale']),
        'choice' => $translator->choice($case['key'], $case['count'], $replace, $case['locale']),
        'has' => $translator->has($case['key'], $case['locale']),
        'has_for_locale' => $translator->hasForLocale($case['key'], $case['locale']),
        'select' => $selector->choose($case['line'], $case['count'], $case['locale']),
        'replace' => (fn ($line, $replace) => $this->makeReplacements($line, $replace))->call($translator, $case['line'], $replace),
    };
    $expected[] = $case;
}

$locales = [];
preg_match_all("/case '([^']+)':/", file_get_contents((new ReflectionClass(MessageSelector::class))->getFileName()), $matches);
$numbers = array_merge(range(0, 130), [200, 1000, 1001, 1011, 1_000_000, -1, -2, -5, -11, -21]);
foreach (array_merge($matches[1], ['xx', 'pt-BR', 'en-US', 'EN', 'sk-SK', 'sk_CZ']) as $locale) {
    $locales[$locale] = array_map(fn ($number) => $selector->getPluralIndex($locale, $number), $numbers);
}

file_put_contents(__DIR__.'/expected.json', json_encode([
    'cases' => $expected,
    'plural_numbers' => $numbers,
    'plural_index' => $locales,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n");

(new Filesystem)->deleteDirectory($tmp);
