<?php

// Runs every case in ../cases through dragonmantank/cron-expression and writes ../fixtures/<group>.json
// plus ../fixtures/manifest.json with provenance.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Cron\CronExpression;

date_default_timezone_set('UTC');

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true, flags: JSON_THROW_ON_ERROR);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

$caseFiles = glob($casesDir . '/*.json') ?: [];
sort($caseFiles);

$manifestFiles = [];
$totalCases = 0;

foreach ($caseFiles as $file) {
    $group = basename($file, '.json');
    $decoded = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $out = [];
    foreach ($decoded['cases'] as $case) {
        $entry = $case;
        $entry['out'] = dispatch($case);
        $out[] = $entry;
    }

    $fixture = [
        'generated_by' => [
            'format_version' => 1,
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];

    $filename = "$group.json";
    file_put_contents(
        "$outDir/$filename",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
    );
    $manifestFiles[$filename] = count($out);
    $totalCases += count($out);
}

ksort($manifestFiles);

$manifest = [
    'format_version' => 1,
    'generator' => 'conformance/php/generate.php',
    'php' => PHP_VERSION,
    'packages' => $versions,
    'files' => $manifestFiles,
    'total_cases' => $totalCases,
];

file_put_contents(
    "$outDir/manifest.json",
    json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
);

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function dispatch(array $case): array
{
    return match ($case['fn']) {
        'parse' => runParse($case),
        'is_valid' => runIsValid($case),
        'set_expression' => runSetExpression($case),
        'set_part' => runSetPart($case),
        'is_due' => runIsDue($case),
        'next_run_date' => runSingleDate($case, false),
        'previous_run_date' => runSingleDate($case, true),
        'multiple_run_dates' => runMultipleDates($case),
        'alias_sequence' => runAliasSequence($case),
        default => throw new InvalidArgumentException("unknown fn {$case['fn']}"),
    };
}

/** @return array<string, mixed> */
function formatDate(DateTimeInterface $dt): array
{
    return [
        'rfc3339' => $dt->format('Y-m-d\TH:i:sP'),
        'timestamp' => $dt->getTimestamp(),
        'timezone' => $dt->getTimezone()->getName(),
    ];
}

function parseInputDate(string $iso, ?string $inputTimezone): DateTimeImmutable
{
    $dt = DateTimeImmutable::createFromFormat('!Y-m-d\TH:i:sP', $iso);
    if ($dt === false) {
        throw new InvalidArgumentException("invalid input instant: $iso");
    }
    if ($inputTimezone !== null) {
        $dt = $dt->setTimezone(new DateTimeZone($inputTimezone));
    }
    return $dt;
}

/** @param array<string, mixed> $case */
function buildCron(array $case): CronExpression
{
    $cron = new CronExpression((string) $case['expression']);
    if (isset($case['max_iterations'])) {
        $cron->setMaxIterationCount((int) $case['max_iterations']);
    }
    return $cron;
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runParse(array $case): array
{
    try {
        $cron = new CronExpression((string) $case['expression']);
        $parts = array_values($cron->getParts());
        $partLookup = [];
        foreach ([0, 1, 2, 3, 4, 5] as $idx) {
            $partLookup[(string) $idx] = $cron->getExpression($idx);
        }
        return [
            'ok' => true,
            'expression' => $cron->getExpression(),
            'to_string' => (string) $cron,
            'parts' => $parts,
            'part_lookup' => $partLookup,
        ];
    } catch (Throwable $e) {
        return [
            'ok' => false,
            'error_class' => get_class($e),
            'error_message' => $e->getMessage(),
        ];
    }
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runIsValid(array $case): array
{
    return [
        'valid' => CronExpression::isValidExpression((string) $case['expression']),
    ];
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runSetExpression(array $case): array
{
    $cron = new CronExpression((string) $case['initial']);
    try {
        $cron->setExpression((string) $case['value']);
        return [
            'ok' => true,
            'expression' => $cron->getExpression(),
            'parts' => array_values($cron->getParts()),
        ];
    } catch (Throwable $e) {
        return [
            'ok' => false,
            'error_class' => get_class($e),
            'error_message' => $e->getMessage(),
            'expression_after' => $cron->getExpression(),
        ];
    }
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runSetPart(array $case): array
{
    $cron = new CronExpression((string) $case['initial']);
    try {
        $cron->setPart((int) $case['position'], (string) $case['value']);
        return [
            'ok' => true,
            'expression' => $cron->getExpression(),
            'parts' => array_values($cron->getParts()),
        ];
    } catch (Throwable $e) {
        return [
            'ok' => false,
            'error_class' => get_class($e),
            'error_message' => $e->getMessage(),
            'expression_after' => $cron->getExpression(),
        ];
    }
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runIsDue(array $case): array
{
    $cron = buildCron($case);
    $dt = parseInputDate((string) $case['current_time'], $case['input_timezone'] ?? null);
    $tz = isset($case['timezone']) ? (string) $case['timezone'] : null;
    return [
        'due' => $cron->isDue($dt, $tz),
    ];
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runSingleDate(array $case, bool $invert): array
{
    $cron = buildCron($case);
    $dt = parseInputDate((string) $case['current_time'], $case['input_timezone'] ?? null);
    $nth = (int) ($case['nth'] ?? 0);
    $allowCurrent = (bool) ($case['allow_current'] ?? false);
    $tz = isset($case['timezone']) ? (string) $case['timezone'] : null;

    try {
        $result = $invert
            ? $cron->getPreviousRunDate($dt, $nth, $allowCurrent, $tz)
            : $cron->getNextRunDate($dt, $nth, $allowCurrent, $tz);
        return [
            'ok' => true,
            'date' => formatDate($result),
        ];
    } catch (Throwable $e) {
        return [
            'ok' => false,
            'error_class' => get_class($e),
            'error_message' => $e->getMessage(),
        ];
    }
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runMultipleDates(array $case): array
{
    $cron = buildCron($case);
    $dt = parseInputDate((string) $case['current_time'], $case['input_timezone'] ?? null);
    $total = (int) $case['total'];
    $invert = (bool) ($case['invert'] ?? false);
    $allowCurrent = (bool) ($case['allow_current'] ?? false);
    $tz = isset($case['timezone']) ? (string) $case['timezone'] : null;

    $results = $cron->getMultipleRunDates($total, $dt, $invert, $allowCurrent, $tz);
    return [
        'dates' => array_map(static fn (DateTimeInterface $d): array => formatDate($d), $results),
    ];
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function runAliasSequence(array $case): array
{
    // Reset any non-builtin aliases before running the step sequence.
    foreach (array_keys(CronExpression::getAliases()) as $name) {
        if (!array_key_exists($name, CronExpression::MAPPINGS)) {
            CronExpression::unregisterAlias($name);
        }
    }

    $steps = [];
    foreach ($case['steps'] as $step) {
        $op = (string) $step['op'];
        if ($op === 'register') {
            try {
                CronExpression::registerAlias((string) $step['alias'], (string) $step['expression']);
                $steps[] = ['op' => $op, 'ok' => true];
            } catch (Throwable $e) {
                $steps[] = [
                    'op' => $op,
                    'ok' => false,
                    'error_class' => get_class($e),
                    'error_message' => $e->getMessage(),
                ];
            }
        } elseif ($op === 'unregister') {
            try {
                $removed = CronExpression::unregisterAlias((string) $step['alias']);
                $steps[] = ['op' => $op, 'ok' => true, 'removed' => $removed];
            } catch (Throwable $e) {
                $steps[] = [
                    'op' => $op,
                    'ok' => false,
                    'error_class' => get_class($e),
                    'error_message' => $e->getMessage(),
                ];
            }
        } elseif ($op === 'supports') {
            $steps[] = [
                'op' => $op,
                'supported' => CronExpression::supportsAlias((string) $step['alias']),
            ];
        } elseif ($op === 'get_aliases') {
            $aliases = CronExpression::getAliases();
            ksort($aliases);
            $steps[] = ['op' => $op, 'aliases' => $aliases];
        } elseif ($op === 'parse') {
            try {
                $cron = new CronExpression((string) $step['expression']);
                $steps[] = ['op' => $op, 'ok' => true, 'expression' => $cron->getExpression()];
            } catch (Throwable $e) {
                $steps[] = [
                    'op' => $op,
                    'ok' => false,
                    'error_class' => get_class($e),
                    'error_message' => $e->getMessage(),
                ];
            }
        } else {
            throw new InvalidArgumentException("unknown alias op: $op");
        }
    }

    // Clean up custom aliases so subsequent cases start clean.
    foreach (array_keys(CronExpression::getAliases()) as $name) {
        if (!array_key_exists($name, CronExpression::MAPPINGS)) {
            CronExpression::unregisterAlias($name);
        }
    }

    return ['steps' => $steps];
}
