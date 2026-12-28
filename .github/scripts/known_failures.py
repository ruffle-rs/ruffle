#!/usr/bin/env python3

"""
Checks whether changes to the output of known failures (`*.ruffle.txt`) bring
it closer to the output of Flash Player, or further from it.
"""

import os
import re
import subprocess
import sys
import tempfile
from collections import namedtuple

SCRIPT_DIR = os.path.dirname(os.path.realpath(__file__))
REPO_DIR = os.path.realpath(os.path.join(SCRIPT_DIR, '../../'))

TESTS_DIR = 'tests/tests/swfs'
RUFFLE_SUFFIX = '.ruffle.txt'

# GitHub shows only this many annotations of each type per step.
MAX_ANNOTATIONS = 10

BETTER = 'better'
WORSE = 'worse'
SAME = 'same'
UNKNOWN = 'unknown'

Result = namedtuple('Result', ['path', 'line', 'verdict', 'expected', 'before', 'after'])
Comparison = namedtuple('Comparison', ['matching', 'total'])


# ===== Utilities ==========================================

def git(*args, ok_codes=(0,)):
    result = subprocess.run(['git', *args], cwd=REPO_DIR, stdout=subprocess.PIPE)
    if result.returncode not in ok_codes:
        raise subprocess.CalledProcessError(result.returncode, result.args)
    return result.stdout.decode('utf-8', 'replace')


def read_file(rev, path):
    if not git('ls-tree', '--name-only', rev, '--', path):
        return None
    # TODO: The test framework should compare traces exactly, currently it ignores
    #   differences in line endings. When it does, don't normalize them here.
    text = git('show', f'{rev}:{path}').replace('\r\n', '\n')
    # Without this, the last line would differ if only one file ended with a newline.
    return text if text.endswith('\n') or not text else text + '\n'


def compare(expected, actual):
    """
    Count the expected lines which are present in the actual output (in the
    same order), and all lines in the actual output.
    """

    # Python's difflib is slow, and doesn't look for the smallest difference.
    with tempfile.TemporaryDirectory() as tmp:
        paths = [os.path.join(tmp, name) for name in ('expected', 'actual')]
        for path, text in zip(paths, (expected, actual)):
            with open(path, 'w', encoding='utf-8') as f:
                f.write(text)
        numstat = git(
            'diff', '--no-index', '--no-ext-diff', '--text', '--minimal', '--numstat', *paths,
            ok_codes=(0, 1),
        )

    missing = int(numstat.split('\t')[1]) if numstat else 0
    return Comparison(expected.count('\n') - missing, actual.count('\n'))


def first_changed_line(base, head, path):
    """
    The line to attach the annotation to, so that it's displayed next to
    the change in the PR. Other lines may not be a part of the visible diff.
    """

    diff = git('diff', '--no-ext-diff', '--no-color', '--unified=0', base, head, '--', path)
    match = re.search(r'^@@ -\S+ \+(\d+)', diff, re.MULTILINE)
    return max(int(match.group(1)), 1) if match else 1


# ===== Checks =============================================

def check_file(base, head, path):
    output_txt_path = path.removesuffix(RUFFLE_SUFFIX) + '.txt'
    line = first_changed_line(base, head, path)

    output_txt = read_file(head, output_txt_path)
    if output_txt is None or read_file(base, output_txt_path) != output_txt:
        # The test itself has changed, there's nothing to compare to.
        return Result(path, line, UNKNOWN, None, None, None)

    expected = output_txt.count('\n')
    before = compare(output_txt, read_file(base, path))
    after = compare(output_txt, read_file(head, path))

    if after.matching != before.matching:
        verdict = BETTER if after.matching > before.matching else WORSE
    elif after.total > before.total:
        # New lines appeared, but none of them match. It's an improvement only
        # if the number of lines is closer to the expected one.
        mismatch_before = abs(before.total - expected)
        mismatch_after = abs(after.total - expected)
        verdict = BETTER if mismatch_after < mismatch_before else WORSE if mismatch_after > mismatch_before else SAME
    elif after.total < before.total:
        # Only lines that didn't match are gone.
        verdict = BETTER
    else:
        verdict = SAME
    return Result(path, line, verdict, expected, before, after)


def check(base, head):
    # Make sure we don't silently stop checking anything when tests are moved.
    files = git('ls-tree', '-r', '-z', '--name-only', head, '--', TESTS_DIR).split('\0')
    if not any(path.endswith(RUFFLE_SUFFIX) for path in files):
        sys.exit(f'::error::No *{RUFFLE_SUFFIX} files found in {TESTS_DIR}, please update {os.path.basename(__file__)}')

    # Added and removed files are skipped on purpose: a test that starts or
    # stops being a known failure is clearly visible in the diff.
    paths = git(
        'diff', '--no-renames', '--diff-filter=M', '--name-only', '-z',
        base, head, '--', f':(glob){TESTS_DIR}/**/*{RUFFLE_SUFFIX}',
    ).split('\0')
    return [check_file(base, head, path) for path in paths if path]


# ===== Reporting ==========================================

def describe(result):
    if result.verdict == UNKNOWN:
        return 'The expected Flash Player output has changed too, so the outputs cannot be compared'

    change = (
        f'matching lines: {result.before.matching} -> {result.after.matching}, '
        f'all lines: {result.before.total} -> {result.after.total}, expected: {result.expected}'
    )
    if result.verdict == BETTER:
        return f'The output is now closer to Flash Player ({change})'
    if result.verdict == WORSE:
        return f'The output is now further from Flash Player ({change})'
    return f'The output has changed, but is as far from Flash Player as before ({change})'


def escape(text, is_property=False):
    text = text.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
    if is_property:
        text = text.replace(':', '%3A').replace(',', '%2C')
    return text


def annotate(level, results):
    shown = results
    if len(results) > MAX_ANNOTATIONS:
        shown = results[:MAX_ANNOTATIONS - 1]

    for result in shown:
        path = escape(result.path, is_property=True)
        print(f'::{level} file={path},line={result.line},title=Known failure::{escape(describe(result))}')

    if len(shown) < len(results):
        hidden = len(results) - len(shown)
        print(f'::{level} title=Known failures::{hidden} more, see the job summary for the full list')


def write_summary(results, path):
    with open(path, 'a', encoding='utf-8') as f:
        f.write('## Changes in known failures\n\n')
        if not results:
            f.write('No outputs of known failures were modified.\n')
            return

        f.write('| Output | Result | Matching lines | All lines | Expected lines |\n')
        f.write('|---|---|--:|--:|--:|\n')
        labels = {
            WORSE: ':warning: Further',
            SAME: 'Same',
            BETTER: 'Closer',
        }
        for result in results:
            name = result.path.removeprefix(f'{TESTS_DIR}/')
            if result.verdict == UNKNOWN:
                f.write(f'| `{name}` | Flash Player output changed | - | - | - |\n')
                continue
            f.write(
                f'| `{name}` | {labels[result.verdict]} '
                f'| {result.before.matching} -> {result.after.matching} '
                f'| {result.before.total} -> {result.after.total} | {result.expected} |\n'
            )


def main():
    if len(sys.argv) != 3:
        sys.exit(f'Usage: {sys.argv[0]} <base revision> <head revision>')

    # The most interesting ones go first.
    order = [WORSE, UNKNOWN, SAME, BETTER]
    results = sorted(check(sys.argv[1], sys.argv[2]), key=lambda r: order.index(r.verdict))

    annotate('warning', [r for r in results if r.verdict == WORSE])
    annotate('notice', [r for r in results if r.verdict != WORSE])

    summary_path = os.environ.get('GITHUB_STEP_SUMMARY')
    if summary_path:
        write_summary(results, summary_path)


if __name__ == '__main__':
    main()
