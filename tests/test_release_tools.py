"""Offline regression tests: python3 -m unittest discover -s tests -p 'test_*.py'."""
import hashlib
import importlib.util
import io
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("check_version", ROOT / "scripts/check-version.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


class SemVerTests(unittest.TestCase):
    def test_precedence(self):
        versions = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta",
                    "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0", "1.0.1", "2.0.0"]
        keys = [check.version_key(v) for v in versions]
        self.assertEqual(keys, sorted(set(keys)))
        self.assertEqual(check.version_key("1.0.0+a"), check.version_key("1.0.0+b"))

    def test_invalid_versions(self):
        for version in ["1.0", "01.0.0", "1.0.0-01", "v1.0.0", "1.0.0-", "1.0.0+a..b"]:
            with self.subTest(version=version), self.assertRaises(ValueError):
                check.version_key(version)

    def test_lock_and_tag_must_match(self):
        manifest = '[package]\nname="rustybottles"\nversion="1.0.0"\n'
        lock = '[[package]]\nname="rustybottles"\nversion="1.0.0"\n'
        self.assertEqual(check.validate(manifest, lock, tag="v1.0.0"), "1.0.0")
        for kwargs in [{"tag": "v0.9.0"}, {"previous": manifest}]:
            with self.assertRaises(ValueError):
                check.validate(manifest, lock, **kwargs)
        with self.assertRaises(ValueError):
            check.validate(manifest, lock.replace('1.0.0', '0.9.0'))

    def test_hook_reads_index_instead_of_worktree(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            def git(*args):
                return subprocess.run(['git', *args], cwd=repo, check=True, capture_output=True)
            def write(version):
                (repo / 'Cargo.toml').write_text(f'[package]\nname="rustybottles"\nversion="{version}"\n')
                (repo / 'Cargo.lock').write_text(f'[[package]]\nname="rustybottles"\nversion="{version}"\n')
            def hook():
                return subprocess.run(['python3', str(ROOT / 'scripts/check-version.py')], cwd=repo, capture_output=True)
            git('init')
            write('1.0.0')
            git('add', '.')
            git('-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', 'commit', '-m', 'Initial')
            write('1.1.0')
            self.assertNotEqual(hook().returncode, 0)  # unstaged bump does not count
            git('add', '.')
            write('0.9.0')
            self.assertEqual(hook().returncode, 0)  # staged bump still counts


class PackagingTests(unittest.TestCase):
    def test_asset_layout_and_checksum(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            (repo / 'scripts').mkdir()
            for name in ['check-version.py', 'package-release.sh']:
                shutil.copy(ROOT / 'scripts' / name, repo / 'scripts' / name)
            (repo / 'Cargo.toml').write_text('[package]\nname="rustybottles"\nversion="1.2.3"\n')
            (repo / 'Cargo.lock').write_text('[[package]]\nname="rustybottles"\nversion="1.2.3"\n')
            subprocess.run(['git', 'init', '-q'], cwd=repo, check=True)
            subprocess.run(['git', 'add', '.'], cwd=repo, check=True)
            subprocess.run(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.com',
                            '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Initial'], cwd=repo, check=True)
            tools = repo / 'tools'
            tools.mkdir()
            cargo = tools / 'cargo'
            cargo.write_text('#!/bin/sh\nmkdir -p target/x86_64-unknown-linux-gnu/release\nprintf executable > target/x86_64-unknown-linux-gnu/release/rustybottles\n')
            cargo.chmod(0o755)
            env = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ['PATH'])
            result = subprocess.run(['sh', 'scripts/package-release.sh', '1.2.3'], cwd=repo,
                                    env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            archive = repo / 'dist/rustybottles-v1.2.3-x86_64-unknown-linux-gnu.tar.gz'
            with tarfile.open(archive) as tar:
                self.assertEqual(tar.getnames(), ['rustybottles'])
            checksum = Path(str(archive) + '.sha256').read_text().split()[0]
            self.assertEqual(checksum, hashlib.sha256(archive.read_bytes()).hexdigest())


class InstallerTests(unittest.TestCase):
    def run_installer(self, downloader='curl', corrupt=False, download_failure=False, wrong_version=False, architecture='x86_64'):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixtures, tools, dest = (root / name for name in ['fixtures', 'tools', 'install'])
            fixtures.mkdir()
            tools.mkdir()
            dest.mkdir()
            previous = dest / 'rustybottles'
            previous.write_text('existing executable')
            asset = 'rustybottles-v1.2.3-x86_64-unknown-linux-gnu.tar.gz'
            archive = fixtures / asset
            binary = b'#!/bin/sh\nprintf "rustybottles 1.2.3\\n"\n'
            if wrong_version:
                binary = binary.replace(b'1.2.3', b'9.9.9')
            with tarfile.open(archive, 'w:gz') as tar:
                info = tarfile.TarInfo('rustybottles')
                info.size, info.mode = len(binary), 0o755
                tar.addfile(info, io.BytesIO(binary))
            digest = '0' * 64 if corrupt else hashlib.sha256(archive.read_bytes()).hexdigest()
            (fixtures / (asset + '.sha256')).write_text(f'{digest}  {asset}\n')
            (fixtures / 'latest').write_text('{"tag_name": "v1.2.3"}')
            for command in ['sh', 'mktemp', 'rm', 'sed', 'cut', 'sha256sum', 'tar', 'mkdir', 'install', 'mv', 'cp', 'basename', 'gzip']:
                (tools / command).symlink_to(shutil.which(command))
            def executable(name, body):
                path = tools / name
                path.write_text('#!/bin/sh\n' + body)
                path.chmod(0o755)
            executable('uname', f'case "$1" in -s) echo Linux;; -m) echo {architecture};; esac\n')
            executable('getconf', 'echo "glibc 2.39"\n')
            # Match downloader options explicitly, keeping the mock independent of argument counts.
            executable(downloader, '''
url= out=
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o|-O) shift; out=$1 ;;
        https://*) url=$1 ;;
    esac
    shift
done
''' + ('exit 22\n' if download_failure else 'cp "$FIXTURES/$(basename "$url")" "$out"\n'))
            env = dict(os.environ, PATH=str(tools), INSTALL_DIR=str(dest), FIXTURES=str(fixtures))
            env.pop('RUSTYBOTTLES_VERSION', None)
            result = subprocess.run(['/bin/sh', str(ROOT / 'install.sh')], env=env, capture_output=True, text=True)
            if corrupt or download_failure or wrong_version or architecture != 'x86_64':
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(previous.read_text(), 'existing executable')
            else:
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(previous.read_bytes(), binary)
                self.assertTrue(os.access(previous, os.X_OK))
            self.assertEqual(list(dest.glob('.rustybottles.*')), [])

    def test_curl(self):
        self.run_installer()

    def test_wget_fallback(self):
        self.run_installer(downloader='wget')

    def test_bad_checksum_preserves_existing_install(self):
        self.run_installer(corrupt=True)

    def test_failed_download_preserves_existing_install(self):
        self.run_installer(download_failure=True)

    def test_wrong_version_preserves_existing_install(self):
        self.run_installer(wrong_version=True)

    def test_arm_is_rejected(self):
        self.run_installer(architecture='aarch64')


if __name__ == '__main__':
    unittest.main()
