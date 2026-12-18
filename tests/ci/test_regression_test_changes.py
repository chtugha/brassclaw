"""Exercise the shared Rust scope reader and actual temporary Git comparisons."""
import difflib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import check_regression_tests as check


def patch(before, after):
    return "".join(difflib.unified_diff(before.splitlines(keepends=True), after.splitlines(keepends=True), n=0))


class RustScopeTests(unittest.TestCase):
    def test_existing_test_assertion_and_file_level_helpers(self):
        for before in [
            '#![cfg(test)]\nuse super::*;\nfn fixture() { assert_eq!(20, cases.len()); }\n',
            '#![cfg(all(test, feature = "db"))]\nfn fixture() { assert_eq!(20, cases.len()); }\n',
            '#[cfg(test)]\nmod cases {\n#[test]\nfn qualification() { assert_eq!(20, cases.len()); }\n}\n',
            '#[tokio::test(flavor = "multi_thread")]\nasync fn qualification() { assert_eq!(20, cases.len()); }\n',
        ]:
            with self.subTest(before=before):
                after = before.replace('20,', '22,')
                self.assertTrue(check.changed_rust_test(after, patch(before, after)))

    def test_production_code_after_test_module_does_not_count(self):
        before = '#[cfg(test)]\nmod cases {\n#[test]\nfn check() {}\n}\nfn production() { consume(20); }\n'
        after = before.replace('consume(20)', 'consume(22)')
        self.assertFalse(check.changed_rust_test(after, patch(before, after)))

    def test_cfg_that_also_allows_production_does_not_count(self):
        before = '#[cfg(any(test, feature = "production"))]\nfn production() { consume(20); }\n'
        after = before.replace('20', '22')
        self.assertFalse(check.changed_rust_test(after, patch(before, after)))

    def test_attribute_lookalikes_in_comments_and_source_strings_do_not_count(self):
        for marker in ['// #[test]', '/*\n#![cfg(test)]\n*/', 'const SOURCE: &str = r#"\n#![cfg(test)]\n"#;']:
            before = marker + '\nfn production() { consume(20); }\n'
            after = before.replace('20', '22')
            with self.subTest(marker=marker):
                self.assertFalse(check.changed_rust_test(after, patch(before, after)))

    def test_new_parameterized_test_is_recognized(self):
        before = 'fn production() {}\n'
        after = before + '#[tokio::test(flavor = "multi_thread")]\nasync fn real_test() { assert!(true); }\n'
        self.assertTrue(check.changed_rust_test(after, patch(before, after)))

    def test_deleted_test_is_not_an_added_regression(self):
        before = '#[test]\nfn regression() { assert!(true); }\n'
        self.assertFalse(check.changed_rust_test('', patch(before, '')))

    def test_mismatched_diff_source_is_an_error(self):
        with self.assertRaises(ValueError):
            check.changed_rust_test('fn production() {}\n', '@@ -0,0 +99 @@\n+unrelated\n')


class GitComparisonTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix='brassclaw-regression-scope-')
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.name', 'Regression fixture')
        self.git('config', 'user.email', 'fixture@example.invalid')
        self.before = '#![cfg(test)]\n#[test]\nfn regression() { assert_eq!(20, cases.len()); }\n'
        self.write('src/fixture.rs', self.before)
        self.git('add', '--', 'src/fixture.rs')
        self.git('commit', '-q', '-m', 'baseline')
        self.base = self.git('rev-parse', 'HEAD').strip()

    def git(self, *args):
        return subprocess.check_output(['git', *args], cwd=self.root, text=True, stderr=subprocess.PIPE)

    def write(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)

    def test_staged_source_is_used_even_when_worktree_replaces_it(self):
        self.write('src/fixture.rs', self.before.replace('20', '22'))
        self.git('add', '--', 'src/fixture.rs')
        self.write('src/fixture.rs', 'fn production() {}\n')
        self.assertEqual(check.changed_tests(staged=True, cwd=self.root), ['src/fixture.rs'])

    def test_unstaged_test_does_not_count_for_staged_production_edit(self):
        self.write('src/production.rs', 'fn production() {}\n')
        self.git('add', '--', 'src/production.rs')
        self.write('src/fixture.rs', self.before.replace('20', '22'))
        self.assertEqual(check.changed_tests(staged=True, cwd=self.root), [])

    def test_exact_commit_source_is_used_instead_of_worktree_or_index(self):
        self.write('src/fixture.rs', self.before.replace('20', '22'))
        self.git('add', '--', 'src/fixture.rs')
        self.git('commit', '-q', '-m', 'actual regression assertions')
        head = self.git('rev-parse', 'HEAD').strip()
        self.write('src/fixture.rs', 'fn production() {}\n')
        self.git('add', '--', 'src/fixture.rs')
        self.assertEqual(check.changed_tests(base=self.base, head=head, cwd=self.root), ['src/fixture.rs'])

    def test_renamed_test_file_with_spaces_uses_new_path(self):
        self.git('mv', '--', 'src/fixture.rs', 'src/renamed fixture.rs')
        self.write('src/renamed fixture.rs', self.before.replace('20', '22'))
        self.git('add', '--', 'src/renamed fixture.rs')
        self.assertEqual(check.changed_tests(staged=True, cwd=self.root), ['src/renamed fixture.rs'])

    def test_existing_root_test_fixture_policy_is_preserved(self):
        self.write('tests/fixtures/original.json', '{"actual": "fixture"}\n')
        self.git('add', '--', 'tests/fixtures/original.json')
        self.assertEqual(check.changed_tests(staged=True, cwd=self.root), ['tests/fixtures/original.json'])

    def test_missing_ref_fails_instead_of_succeeding(self):
        with self.assertRaises(subprocess.CalledProcessError):
            check.changed_tests(base='missing-ref', head=self.base, cwd=self.root)

    def test_base_only_test_change_does_not_count_as_a_pr_test(self):
        self.git('branch', 'feature', self.base)
        self.write('src/fixture.rs', self.before.replace('20', '22'))
        self.git('add', '--', 'src/fixture.rs')
        self.git('commit', '-q', '-m', 'base-only assertions')
        base = self.git('rev-parse', 'HEAD').strip()
        self.git('switch', '-q', 'feature')
        self.write('src/production.rs', 'fn production() {}\n')
        self.git('add', '--', 'src/production.rs')
        self.git('commit', '-q', '-m', 'production-only feature')
        head = self.git('rev-parse', 'HEAD').strip()
        self.assertEqual(check.changed_tests(base=base, head=head, cwd=self.root), [])

    def test_comparison_modes_cannot_be_mixed(self):
        with self.assertRaises(ValueError):
            check.changed_tests(staged=True, base=self.base, cwd=self.root)

    def run_hook(self):
        scripts = self.root / 'scripts'
        scripts.mkdir(exist_ok=True)
        for name in ['check_no_panics.py', 'check_regression_tests.py', 'commit-msg-regression.sh']:
            shutil.copy2(ROOT / 'scripts' / name, scripts / name)
        message = self.root / 'COMMIT_MESSAGE'
        message.write_text('fix: actual fixture behavior\n')
        return subprocess.run(['bash', str(scripts / 'commit-msg-regression.sh'), str(message)],
                              cwd=self.root, text=True, capture_output=True)

    def test_actual_hook_accepts_existing_test_assertion_change(self):
        self.write('src/fixture.rs', self.before.replace('20', '22'))
        self.git('add', '--', 'src/fixture.rs')
        result = self.run_hook()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_actual_hook_blocks_production_only_fix_without_marker(self):
        self.write('src/production.rs', 'fn production() {}\n')
        self.git('add', '--', 'src/production.rs')
        result = self.run_hook()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn('REGRESSION TEST REQUIRED', result.stdout)

    def test_cli_reports_missing_git_ref_and_fails_closed(self):
        result = subprocess.run([sys.executable, str(ROOT / 'scripts/check_regression_tests.py'),
                                 '--base', 'missing-ref', '--head', self.base],
                                cwd=self.root, text=True, capture_output=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn('Git failed', result.stdout)
        self.assertIn('fatal:', result.stdout)


if __name__ == '__main__':
    unittest.main()
