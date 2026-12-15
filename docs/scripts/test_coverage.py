"""Tests of docs/scripts/coverage's reading of tier 1 scenarios (ADR-1504 D7), cases and
the streams' tags in tools/conformance/corpus/covers.tsv, of the one form of a link and
the stores of visual test cases it reads with the report of orphan tests (ADR-1503 D11),
and of how --update runs cargo to regenerate tools/conformance/COVERAGE.md.

Run with `python3 -I -B docs/scripts/test_coverage.py`.
"""

import contextlib
import importlib.machinery
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load():
    loader = importlib.machinery.SourceFileLoader('coverage_script', str(HERE / 'coverage'))
    spec = importlib.util.spec_from_loader('coverage_script', loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


coverage = load()

COVERS = 'cov' + 'ers'
TAG = f'# {COVERS}: DEC-1, input.legacy\n'


class Scenarios(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / 'tools/conformance/scenarios').mkdir(parents=True)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, rel, text):
        path = self.root / rel
        path.write_text(text, encoding='utf-8')
        return path

    def scan(self, rel, text, unapproved=()):
        found, errors = [], []
        coverage.scan_scenario(self.write(rel, text), rel, found, errors, set(unapproved))
        return found, errors

    def test_a_reviewed_scenarios_tag_names_its_file(self):
        rel = 'tools/conformance/scenarios/key-cursor.scenario'
        found, errors = self.scan(rel, '# spec: x\n' + TAG + 'size 4 1\n')
        self.assertEqual(errors, [])
        self.assertEqual(found, [('DEC-1', rel, f'{rel}:2'), ('input.legacy', rel, f'{rel}:2')])

    def test_an_unapproved_scenarios_tag_is_read_but_does_not_count(self):
        rel = 'tools/conformance/scenarios/key-cursor.scenario'
        found, errors = self.scan(rel, '# spec: x\n' + TAG + 'size 4 1\n', unapproved={'key-cursor'})
        self.assertEqual(errors, [])
        self.assertEqual(found, [('DEC-1', None, f'{rel}:2'), ('input.legacy', None, f'{rel}:2')])

    def test_a_capability_scenario_carries_no_tag(self):
        rel = 'tools/conformance/scenarios/da1.scenario'
        found, errors = self.scan(rel, '# spec: x\n# capability: da1\n' + TAG + 'size 4 1\n')
        self.assertEqual(found, [])
        self.assertEqual(len(errors), 1)
        self.assertIn('a capability scenario carries no covers tag', errors[0])

    def test_the_unapproved_list_gives_its_names_and_skips_its_comments(self):
        self.write(coverage.UNAPPROVED,
                   '# NAME<TAB>REASON\nkey-cursor\tnew\n\ntabs-hts\tnew\n')
        errors = []
        self.assertEqual(coverage.unapproved_names(self.root, errors), {'key-cursor', 'tabs-hts'})
        self.assertEqual(errors, [])
        self.assertEqual(coverage.unapproved_names(self.root / 'none', errors), set())

    def test_an_unapproved_line_without_a_tab_and_a_reason_is_refused(self):
        self.write(coverage.UNAPPROVED, 'key-cursor\nmouse-sgr\t \npaste-plain\tnew\n')
        errors = []
        self.assertEqual(coverage.unapproved_names(self.root, errors), {'paste-plain'})
        self.assertEqual([e.split(': ')[0] for e in errors],
                         [f'{coverage.UNAPPROVED}:1', f'{coverage.UNAPPROVED}:2'])

    def test_a_reviewed_cases_tag_names_its_file(self):
        rel = coverage.CASES_DIR + 'tabs-hts.case'
        (self.root / coverage.CASES_DIR).mkdir(parents=True)
        found, errors = self.scan(rel, '# spec: x\n' + TAG + 'size 4 1\n')
        self.assertEqual(errors, [])
        self.assertEqual(found, [('DEC-1', rel, f'{rel}:2'), ('input.legacy', rel, f'{rel}:2')])

    def test_the_unapproved_list_keeps_a_cases_tag_from_counting(self):
        (self.root / coverage.CASES_DIR).mkdir(parents=True)
        self.write(coverage.UNAPPROVED, '# NAME<TAB>REASON\ntabs-hts\tnot reviewed yet\n')
        errors = []
        listed = coverage.unapproved_names(self.root, errors)
        self.assertEqual((listed, errors), ({'tabs-hts'}, []))
        rel = coverage.CASES_DIR + 'tabs-hts.case'
        found, errors = self.scan(rel, '# spec: x\n' + TAG + 'size 4 1\n', unapproved=listed)
        self.assertEqual(errors, [])
        self.assertEqual(found, [('DEC-1', None, f'{rel}:2'), ('input.legacy', None, f'{rel}:2')])

    def test_a_cases_tag_on_an_unknown_id_is_an_error(self):
        rel = coverage.CASES_DIR + 'tabs-hts.case'
        (self.root / coverage.CASES_DIR).mkdir(parents=True)
        found, errors = self.scan(rel, '# spec: x\n# cov' + 'ers: ctl.no-such-row\nsize 4 1\n')
        self.assertEqual(errors, [])
        tests = coverage.tests_by_row(found, {'ctl.tabs': None}, errors)
        self.assertEqual(tests, {'ctl.tabs': set()})
        self.assertEqual(errors, [f'{rel}:2: unknown id `ctl.no-such-row`'])

    def streams(self, table, unapproved=()):
        (self.root / coverage.CASES_DIR).mkdir(parents=True)
        for name in ('alt-screen', 'six-cursor'):
            self.write(coverage.CASES_DIR + name + '.bin', '')
        self.write(coverage.CASES_DIR + 'tabs-hts.case', '')
        self.write(coverage.STREAM_TAGS, table)
        found, errors = [], []
        count = coverage.scan_stream_tags(self.root, found, errors, set(unapproved))
        return count, found, errors

    def test_a_streams_tag_names_its_file_unless_the_case_is_unapproved(self):
        count, found, errors = self.streams(
            '# NAME<TAB>IDS\nalt-screen\tDEC-1049, ctl.edit\nsix-cursor\timage.sixel\n',
            unapproved={'six-cursor'})
        where = coverage.STREAM_TAGS
        stream = coverage.CASES_DIR + 'alt-screen.bin'
        self.assertEqual((count, errors), (2, []))
        self.assertEqual(found, [('DEC-1049', stream, f'{where}:2'), ('ctl.edit', stream, f'{where}:2'),
                                 ('image.sixel', None, f'{where}:3')])

    def test_a_streams_tag_on_no_stream_twice_or_without_ids_is_an_error(self):
        count, found, errors = self.streams(
            'alt-screen\tDEC-1049\nalt-screen\tctl.edit\nno-such-case\tctl.edit\n'
            'tabs-hts\tctl.tabs\nsix-cursor\t\n')
        self.assertEqual((count, found), (1, [('DEC-1049', coverage.CASES_DIR + 'alt-screen.bin',
                                               f'{coverage.STREAM_TAGS}:1')]))
        self.assertEqual([e.split(': ', 1)[0] for e in errors],
                         [f'{coverage.STREAM_TAGS}:{n}' for n in (2, 3, 4, 5)])
        self.assertIn('tagged again', errors[0])
        self.assertIn('has no stream', errors[1])
        self.assertIn('readable case', errors[2])

    def test_covers_inside_a_name_is_no_tag_and_a_block_comment_tag_is_an_error(self):
        for line, wrong in (
            ('pub const D_COVERS: &str = "Covers";', False),
            ('let covers: Vec<u32> = Vec::new();', True),
            ('/* covers: DEC-1 */', True),
        ):
            errors = []
            coverage.read_tag(coverage.RUST_TAG, line, 'f.rs:1', [], errors)
            self.assertEqual(bool(errors), wrong, line)

    def test_a_tag_whose_ids_are_parted_by_spaces_is_refused(self):
        rel = 'tools/conformance/scenarios/key-cursor.scenario'
        found, errors = self.scan(rel, f'# {COVERS}: DEC-1 input.legacy\nsize 4 1\n')
        self.assertEqual(found, [])
        self.assertEqual(len(errors), 1)
        self.assertIn('`DEC-1 input.legacy` is not an id', errors[0])

    def test_a_streams_tag_whose_ids_are_parted_by_spaces_is_refused(self):
        count, found, errors = self.streams('alt-screen\tDEC-1049 ctl.edit\n')
        self.assertEqual((count, found), (1, []))
        self.assertEqual(len(errors), 1)
        self.assertIn('`DEC-1049 ctl.edit` is not an id', errors[0])

    def test_a_capability_scenario_is_linked_to_its_capabilitys_rows(self):
        self.write(coverage.CAPABILITIES,
                   '# NAME STATUS ISSUE ROWS NOTE\nda1 works - query.da1,query.da2 DA1\n'
                   'none works - - no rows\n')
        errors = []
        capabilities = coverage.capability_rows(self.root, errors)
        self.assertEqual(errors, [])
        links = {}
        for name in ('da1', 'none'):
            rel = f'tools/conformance/scenarios/{name}.scenario'
            coverage.scan_scenario(self.write(rel, f'# capability: {name}\nsize 4 1\n'), rel,
                                   [], errors, set(), links, capabilities)
        self.assertEqual(errors, [])
        self.assertEqual(links['scenarios/da1.scenario'][0], ['query.da1', 'query.da2'])
        self.assertEqual(links['scenarios/none.scenario'][0], [])

    def test_the_trees_scenarios_read_without_error(self):
        found, errors, links = [], [], {}
        counts = coverage.scan(found, errors, links)
        self.assertEqual(errors, [])
        self.assertEqual(coverage.empty_stores(links), [])
        self.assertGreater(counts['.scenario'], 0)
        self.assertGreater(counts['.case'], 0)
        self.assertGreater(counts['streams'], 0)
        listed = coverage.unapproved_names(coverage.ROOT, errors)
        self.assertEqual(errors, [])
        for _, test, where in found:
            name = Path(where.split(':')[0]).stem
            if where.startswith(('tools/conformance/scenarios/', coverage.CASES_DIR)):
                self.assertEqual(test is None, name in listed, where)
            if where.startswith(coverage.STREAM_TAGS) and test is not None:
                self.assertNotIn(Path(test).stem, listed, where)


class LinkForm(unittest.TestCase):
    """The one form of a link: ids parted by commas, each a row's id or ADR-NNNN DN."""

    def ids(self, text):
        errors = []
        return coverage.link_ids(text, 'f:1', errors), errors

    def test_ids_parted_by_commas_read_rows_and_decisions(self):
        self.assertEqual(self.ids('sgr.bold, DEC-2026,ADR-1401 D16'),
                         (['sgr.bold', 'DEC-2026', 'ADR-1401 D16'], []))

    def test_a_comma_may_end_a_link_that_goes_on_in_the_next_tag_line(self):
        self.assertEqual(self.ids('sgr.bold, sgr.dim,'), (['sgr.bold', 'sgr.dim'], []))

    def test_spaces_an_empty_id_and_a_malformed_decision_are_refused(self):
        for text, part in (('sgr.bold sgr.dim', 'sgr.bold sgr.dim'),
                           ('ADR-1401 D16 sgr.bold', 'ADR-1401 D16 sgr.bold'),
                           ('ADR-1401', 'ADR-1401'), ('ADR-1401 D0', 'ADR-1401 D0'),
                           ('sgr.bold; sgr.dim', 'sgr.bold; sgr.dim'), ('Sgr.Bold', 'Sgr.Bold')):
            ids, errors = self.ids(text)
            self.assertEqual(ids, [], text)
            self.assertEqual(len(errors), 1, text)
            self.assertIn(f'`{part}` is not an id', errors[0])
        ids, errors = self.ids('sgr.bold,, sgr.dim')
        self.assertEqual(ids, ['sgr.bold', 'sgr.dim'])
        self.assertIn('an empty id between commas', errors[0])

    def test_an_id_naming_no_row_or_decision_is_refused(self):
        decisions = {'ADR-1401': {16}}
        self.assertIsNone(coverage.unknown_decision('ADR-1401 D16', decisions))
        self.assertIn('has no decision D17', coverage.unknown_decision('ADR-1401 D17', decisions))
        self.assertIn('which no record is', coverage.unknown_decision('ADR-9998 D1', decisions))  # adr-cite-ignore: no such record, on purpose
        errors = []
        links = {'tier 2': {'bold': (['sgr.bold', 'sgr.no-such-row', 'ADR-1401 D17'], 't:3')},
                 'tier 1': {'x': (['sgr.no-such-row'], 'u:1')}}
        coverage.check_links(links, {'sgr.bold': None}, decisions, errors)
        self.assertEqual(errors, ['t:3: unknown id `sgr.no-such-row`',
                                  't:3: `ADR-1401 D17`: ADR-1401 has no decision D17'])

    def test_a_tier_1_tag_may_name_a_decision(self):
        errors = []
        found = [('ADR-1401 D16', 'a.case', 'a:1'), ('ADR-1401 D99', 'a.case', 'a:2')]
        coverage.tests_by_row(found, {'sgr.bold': None}, errors, {'ADR-1401': {16}})
        self.assertEqual(errors, ['a:2: `ADR-1401 D99`: ADR-1401 has no decision D99'])


class Stores(unittest.TestCase):
    """The stores of visual test cases besides tier 1, each read as text."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')
        return rel

    def test_tier_2s_rows_read_their_ids_and_orphans(self):
        self.write(coverage.TIER2_TRACES, (
            'const fn t(name: &\'static str, requirement: Requirement) -> Trace {}\n'
            'const TRACES: &[Trace] = &[\n'
            '    t("blocks", Verifies(&["text.sprites"]), NONE),\n'
            '    t(\n        "edges",\n        Verifies(&["platform.compositor", "ADR-1310 D10"]),\n'
            '        n(None, None, None),\n    ),\n'
            '    t("redraw", Orphan, NONE),\n];\n'))
        errors = []
        links = coverage.tier2_links(self.root, errors)
        self.assertEqual(errors, [])
        self.assertEqual(links, {
            'blocks': (['text.sprites'], f'{coverage.TIER2_TRACES}:3'),
            'edges': (['platform.compositor', 'ADR-1310 D10'], f'{coverage.TIER2_TRACES}:4'),
            'redraw': ([], f'{coverage.TIER2_TRACES}:9')})

    def test_tier_2s_string_of_two_ids_and_an_unreadable_row_are_refused(self):
        self.write(coverage.TIER2_TRACES, (
            't("bold", Verifies(&["sgr.bold, sgr.dim"]), NONE),\n'
            't("dim", Verifies(&[DIM]), NONE),\n'
            't("blink", Unstated, NONE),\n'))
        errors = []
        links = coverage.tier2_links(self.root, errors)
        self.assertEqual(links, {'bold': ([], f'{coverage.TIER2_TRACES}:1')})
        self.assertEqual(len(errors), 3)
        self.assertIn('`sgr.bold, sgr.dim` is not an id', errors[0])
        self.assertIn('Verifies of dim is not a list of ids', errors[1])
        self.assertIn('requirement of blink is neither Orphan nor', errors[2])

    def test_tier_3s_screens_read_their_leading_covers_lines(self):
        files = [
            self.write(coverage.TIER3_SCREENS + 'sgr.sh',
                       f'#!/bin/bash\n# {COVERS}: sgr.bold, ADR-1302 D5\n# The caption.\n'
                       f'echo\n# {COVERS}: sgr.dim\n'),
            self.write(coverage.TIER3_SCREENS + 'flood.sh', '# A timing.\necho\n'),
            self.write(coverage.TIER3_SCREENS + 'acceptance.inc', f'# {COVERS}: sgr.dim\n'),
        ]
        errors = []
        links = coverage.tier3_screen_links(self.root, files, errors)
        self.assertEqual(errors, [])
        self.assertEqual(links, {
            'sgr': (['sgr.bold', 'ADR-1302 D5'], f'{coverage.TIER3_SCREENS}sgr.sh:2'),
            'flood': ([], f'{coverage.TIER3_SCREENS}flood.sh')})

    def test_tier_3s_run_view_scene_takes_its_test_cases_links(self):
        files = [
            self.write(coverage.TIER3_SCREENS + 'showcase-emoji.sh',
                       '#!/bin/sh\n# The caption.\n. ./common.inc\n'
                       'run_view 120x27 text/cjk emoji/emoji text/ascii\n'),
            self.write(coverage.TIER3_SCREENS + 'showcase-gone.sh',
                       'run_view 120x27 text/cjk text/gone\n'),
        ]
        testcases = {'text/cjk': (['text.wide', 'text.cluster'], 'a'),
                     'emoji/emoji': (['text.wide', 'emoji.color'], 'b'),
                     'text/ascii': ([], 'c')}
        errors = []
        links = coverage.tier3_screen_links(self.root, files, errors, testcases)
        self.assertEqual(links, {
            'showcase-emoji': (['text.wide', 'text.cluster', 'emoji.color'],
                               f'{coverage.TIER3_SCREENS}showcase-emoji.sh:4'),
            'showcase-gone': (['text.wide', 'text.cluster'],
                              f'{coverage.TIER3_SCREENS}showcase-gone.sh:1')})
        self.assertEqual(len(errors), 1)
        self.assertIn('names text/gone, which is no test case', errors[0])

    def test_tier_3s_malformed_and_misspelt_covers_lines_are_refused(self):
        files = [
            self.write(coverage.TIER3_SCREENS + 'a.sh', f'# {COVERS}: sgr.bold sgr.dim\n'),
            self.write(coverage.TIER3_SCREENS + 'b.sh', f'#{COVERS}:sgr.bold\n'),
            self.write(coverage.TIER3_SCREENS + 'c.sh', f'# Covers: sgr.bold\n'),
        ]
        errors = []
        links = coverage.tier3_screen_links(self.root, files, errors)
        self.assertEqual([ids for ids, _ in links.values()], [[], [], []])
        self.assertEqual(len(errors), 3)
        self.assertIn('`sgr.bold sgr.dim` is not an id', errors[0])
        self.assertIn("form the screen's header cannot read", errors[1])
        self.assertIn("form the screen's header cannot read", errors[2])

    def test_tier_3s_variants_read_as_text(self):
        self.write('tools/tier3/t3_use_cases.py', 'VARIANT = "use-cases"\n')
        self.write(coverage.TIER3_REQUIREMENTS, (
            'x = 1\n'
            'REQUIREMENTS = {\n'
            '    # a comment\n'
            '    "seat": "platform.libseat, ADR-1400 D3",\n'
            '    "power-off": "",\n'
            '    **{name: "ADR-1204 D16" for name in t3_fonts.variants()},\n'
            '    t3_use_cases.VARIANT: "ADR-1516 D6",\n'
            '}\n'
            'OTHER = {\n    "not": "read",\n}\n'))
        errors = []
        links = coverage.tier3_variant_links(self.root, errors)
        self.assertEqual(errors, [])
        where = coverage.TIER3_REQUIREMENTS
        self.assertEqual(links, {
            'seat': (['platform.libseat', 'ADR-1400 D3'], f'{where}:4'),
            'power-off': ([], f'{where}:5'),
            't3_fonts.variants()': (['ADR-1204 D16'], f'{where}:6'),
            'use-cases': (['ADR-1516 D6'], f'{where}:7')})

    def test_tier_3s_malformed_or_unreadable_variant_entries_are_refused(self):
        self.write(coverage.TIER3_REQUIREMENTS, (
            'REQUIREMENTS = {\n'
            '    "seat": "platform.libseat ADR-1400 D3",\n'
            '    "split": LINK,\n'
            '}\n'))
        errors = []
        links = coverage.tier3_variant_links(self.root, errors)
        self.assertEqual(links, {'seat': ([], f'{coverage.TIER3_REQUIREMENTS}:2')})
        self.assertEqual(len(errors), 2)
        self.assertIn('is not an id', errors[0])
        self.assertIn('cannot read as text', errors[1])

    def test_the_test_repositorys_covers_field_and_none(self):
        files = [
            self.write(coverage.TESTCASES_DIR + 'attributes/each.testcase',
                       f'title: Each\n{COVERS}: sgr.bold, ADR-1004 D6\nfixture:\n'
                       f'1 {COVERS}: sgr.dim\n'),
            self.write(coverage.TESTCASES_DIR + 'text/ascii.testcase',
                       f'title: ASCII\n{COVERS}: none\nfixture:\n1 x\n'),
        ]
        errors = []
        links = coverage.testcase_links(self.root, files, errors)
        self.assertEqual(errors, [])
        self.assertEqual(links, {
            'attributes/each': (['sgr.bold', 'ADR-1004 D6'],
                                f'{coverage.TESTCASES_DIR}attributes/each.testcase:2'),
            'text/ascii': ([], f'{coverage.TESTCASES_DIR}text/ascii.testcase:2')})

    def test_the_test_repositorys_malformed_missing_or_doubled_field_is_refused(self):
        files = [
            self.write(coverage.TESTCASES_DIR + 'a/one.testcase', f'{COVERS}: sgr.bold sgr.dim\n'),
            self.write(coverage.TESTCASES_DIR + 'a/two.testcase', 'title: Two\nfixture:\n'),
            self.write(coverage.TESTCASES_DIR + 'a/three.testcase',
                       f'{COVERS}: sgr.bold\n{COVERS}: sgr.dim\n'),
        ]
        errors = []
        links = coverage.testcase_links(self.root, files, errors)
        self.assertEqual(links['a/three'][0], ['sgr.bold'])
        self.assertEqual(len(errors), 3)
        self.assertIn('is not an id', errors[0])
        self.assertIn('no covers field', errors[1])
        self.assertIn('a second covers field', errors[2])


class Report(unittest.TestCase):
    def test_the_report_lists_orphans_with_counts_and_each_rows_test_cases(self):
        table = coverage.Table.__new__(coverage.Table)
        table.header = ['id', 'status', 'layer', 'tests']
        counted = [(table, ['sgr.bold', 'supported', 'text', '']),
                   (table, ['sgr.dim', 'supported', 'text', ''])]
        links = {
            'tier 1': {'cases/a.case': (['sgr.bold'], 'a'), 'cases/b.bin': ([], 'b')},
            'tier 2': {'bold': (['sgr.bold', 'ADR-1302 D5'], 'c')},
            "tier 3's screens": {'flood': ([], 'd')},
            "tier 3's variants": {'seat': (['ADR-1400 D3'], 'e')},
            'the test repository': {'text/ascii': ([], 'f')},
        }
        out = io.StringIO()
        coverage.report(links, counted, out)
        text = out.getvalue()
        self.assertIn('  tier 1: 1 of 2\n    cases/b.bin\n', text)
        self.assertIn('  tier 2: 0 of 1\n', text)
        self.assertIn("  tier 3's screens: 1 of 1\n    flood\n", text)
        self.assertIn('  the test repository: 1 of 1\n    text/ascii\n', text)
        self.assertIn('  sgr.bold: tier 1 cases/a.case; tier 2 bold\n', text)
        self.assertIn('  sgr.dim: none, a coverage gap\n', text)
        self.assertIn('  coverage gaps: 1 of 2 rows have no visual test case\n', text)
        self.assertIn("  ADR-1302 D5: tier 2 bold\n  ADR-1400 D3: tier 3's variants seat\n", text)

    def test_a_store_that_yields_no_test_case_is_named(self):
        links = {store: {'x': ([], 'w')} for store in coverage.STORES}
        self.assertEqual(coverage.empty_stores(links), [])
        links['tier 2'] = {}
        del links["tier 3's variants"]
        self.assertEqual(coverage.empty_stores(links), ['tier 2', "tier 3's variants"])


# A stand-in for cargo. Like the real test, it writes COVERAGE.md only when
# VTIUM_CONFORMANCE_BLESS is set, and then prints cargo's line for one passed test.
BLESS = (
    "import os, sys\n"
    "if os.environ.get('VTIUM_CONFORMANCE_BLESS'):\n"
    "    open('tools/conformance/COVERAGE.md', 'w').write('# Coverage\\n')\n"
    "print('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out')\n"
    "sys.exit(0 if os.environ.get('VTIUM_CONFORMANCE_BLESS') else 101)\n"
)


class CoverageMap(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / 'tools/conformance').mkdir(parents=True)
        self.map = self.root / coverage.COVERAGE_MAP
        self.map.write_text('stale\n', encoding='utf-8')

    def tearDown(self):
        self.dir.cleanup()

    def run_with(self, script):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = coverage.write_coverage_map(self.root, [sys.executable, '-c', script])
        return code, out.getvalue(), err.getvalue()

    def test_update_runs_the_test_with_the_bless_variable_and_names_the_rewritten_file(self):
        code, out, _ = self.run_with(BLESS)
        self.assertEqual(code, 0)
        self.assertEqual(self.map.read_text(encoding='utf-8'), '# Coverage\n')
        self.assertIn(f'coverage: rewrote {coverage.COVERAGE_MAP}', out)

    def test_an_unchanged_map_is_not_reported_as_rewritten(self):
        self.map.write_text('# Coverage\n', encoding='utf-8')
        code, out, _ = self.run_with(BLESS)
        self.assertEqual(code, 0)
        self.assertNotIn('rewrote', out)

    def test_a_failing_cargo_fails_update_and_its_output_is_shown(self):
        code, _, err = self.run_with("import sys; sys.stderr.write('error[E0425]: x\\n'); sys.exit(101)")
        self.assertEqual(code, 1)
        self.assertIn('error[E0425]: x', err)
        self.assertIn('cargo exited with status 101', err)
        self.assertEqual(self.map.read_text(encoding='utf-8'), 'stale\n')

    def test_a_cargo_run_that_ran_no_test_fails_update(self):
        code, _, err = self.run_with("print('test result: ok. 0 passed; 0 failed; 43 filtered out')")
        self.assertEqual(code, 1)
        self.assertIn(f'cargo ran no test named {coverage.COVERAGE_TEST}', err)

    def test_a_missing_cargo_fails_update(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = coverage.write_coverage_map(self.root, [str(self.root / 'no-such-cargo')])
        self.assertEqual(code, 1)
        self.assertIn('cannot run cargo', err.getvalue())


class SequencePages(unittest.TestCase):
    """--update runs vtium-term's test with VTIUM_TERM_BLESS=1, which writes
    docs/sequences/, and says when a page changed."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.pages = self.root / coverage.SEQUENCES.path
        self.pages.mkdir(parents=True)
        (self.pages / 'index.md').write_text('stale\n', encoding='utf-8')

    def tearDown(self):
        self.dir.cleanup()

    def run_with(self, script):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = coverage.write_sequence_pages(self.root, [sys.executable, '-c', script])
        return code, out.getvalue(), err.getvalue()

    def test_update_blesses_vtium_terms_test_and_names_the_rewritten_folder(self):
        script = ("import os, sys\n"
                  "if os.environ.get('VTIUM_TERM_BLESS') != '1': sys.exit(3)\n"
                  "open('docs/sequences/index.md', 'w').write('# Escape sequences\\n')\n"
                  "print('test result: ok. 1 passed; 0 failed')")
        code, out, _ = self.run_with(script)
        self.assertEqual(code, 0)
        self.assertEqual((self.pages / 'index.md').read_text(encoding='utf-8'), '# Escape sequences\n')
        self.assertIn(f'coverage: rewrote {coverage.SEQUENCES.path}', out)
        self.assertIn('generated_documents_of_the_sequences_match_the_tables', ' '.join(coverage.SEQUENCES.cargo))

    def test_unchanged_pages_are_not_reported_as_rewritten(self):
        code, out, _ = self.run_with("print('test result: ok. 1 passed; 0 failed')")
        self.assertEqual(code, 0)
        self.assertNotIn('rewrote', out)


if __name__ == '__main__':
    unittest.main()
