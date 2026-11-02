"""Archive integrity and extraction guards use only invented local packages."""
import hashlib
import io
import pathlib
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

from archive_install import install_archive


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = pathlib.Path(self.temp.name)
        self.archive = self.root / 'candidate.tar.gz'
        self.checksum = self.root / 'candidate.tar.gz.sha256'

    def package(self, name='kedvio', kind=tarfile.REGTYPE, extra=False):
        with tarfile.open(self.archive, 'w:gz') as package:
            member = tarfile.TarInfo(name)
            member.type = kind
            member.linkname = '/outside'
            member.size = 4 if kind == tarfile.REGTYPE else 0
            package.addfile(member, io.BytesIO(b'test') if member.size else None)
            if extra:
                package.addfile(tarfile.TarInfo('extra'))
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.checksum.write_text(digest + '  ' + self.archive.name + '\n')

    def test_valid_archive_installs_exact_bytes_into_fresh_prefix(self):
        self.package()
        prefix, receipt = install_archive(self.archive, self.checksum)
        self.addCleanup(shutil.rmtree, prefix)
        self.assertEqual((prefix / 'bin/kedvio').read_bytes(), b'test')
        self.assertEqual((prefix / 'bin/kedvio').stat().st_mode & 0o777, 0o700)
        self.assertEqual(receipt['binary_sha256'], hashlib.sha256(b'test').hexdigest())
        self.assertEqual(receipt['publisher_authenticity'], 'not_established_by_checksum')
        self.assertFalse((prefix / '.crates2.json').exists())

    def test_tampered_archive_is_rejected(self):
        self.package()
        self.archive.write_bytes(self.archive.read_bytes() + b'tampered')
        with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
            install_archive(self.archive, self.checksum)

    def test_wrong_filename_and_multiple_receipts_are_rejected(self):
        self.package()
        receipt = self.checksum.read_text()
        for value in (receipt.replace('candidate.tar.gz', 'other.tar.gz'), receipt * 2):
            self.checksum.write_text(value)
            with self.assertRaisesRegex(ValueError, 'exact archive filename'):
                install_archive(self.archive, self.checksum)

    def test_links_traversal_directories_and_extra_members_are_rejected(self):
        for name, kind, extra in [('kedvio', tarfile.SYMTYPE, False),
                                  ('kedvio', tarfile.LNKTYPE, False),
                                  ('../kedvio', tarfile.REGTYPE, False),
                                  ('/kedvio', tarfile.REGTYPE, False),
                                  ('kedvio', tarfile.DIRTYPE, False),
                                  ('kedvio', tarfile.REGTYPE, True)]:
            with self.subTest(name=name, kind=kind, extra=extra):
                self.package(name, kind, extra)
                with self.assertRaises(ValueError):
                    install_archive(self.archive, self.checksum)

    def test_empty_archive_is_rejected(self):
        with tarfile.open(self.archive, 'w:gz'):
            pass
        self.checksum.write_text(hashlib.sha256(self.archive.read_bytes()).hexdigest()
                                 + '  ' + self.archive.name)
        with self.assertRaisesRegex(ValueError, 'bounded regular'):
            install_archive(self.archive, self.checksum)

    def test_size_limits_reject_before_installing(self):
        self.package()
        with mock.patch('archive_install.MAX_ARCHIVE_BYTES', 1):
            with self.assertRaisesRegex(ValueError, 'limit'):
                install_archive(self.archive, self.checksum)
        with mock.patch('archive_install.MAX_BINARY_BYTES', 1):
            with self.assertRaisesRegex(ValueError, 'bounded regular'):
                install_archive(self.archive, self.checksum)

    def test_decompression_is_bounded_before_tar_header_parsing(self):
        self.package()
        with mock.patch('archive_install.MAX_TAR_BYTES', 1024):
            with mock.patch('archive_install.tarfile.open') as parse:
                with self.assertRaisesRegex(ValueError, 'Decompressed archive'):
                    install_archive(self.archive, self.checksum)
                parse.assert_not_called()

    @unittest.skipUnless(sys.platform == 'darwin', 'AppleDouble packaging is macOS-specific')
    def test_release_packaging_excludes_host_extended_attributes(self):
        binary = self.root / 'kedvio'
        binary.write_bytes(b'invented executable')
        subprocess.run(['xattr', '-w', 'com.kedvio.acceptance', 'invented', str(binary)], check=True)
        workflow = pathlib.Path(__file__).resolve().parents[2] / '.github/workflows/release.yml'
        command = re.search(r'^          (.*tar -czf .*\n)', workflow.read_text(), re.M)
        self.assertIsNotNone(command, 'Release archive command must remain covered')
        subprocess.run(['bash', '-c', command[1]], check=True,
                       env={**os.environ, 'binary': str(binary), 'archive': str(self.archive)})
        with tarfile.open(self.archive) as package:
            self.assertEqual(package.getnames(), ['kedvio'])


if __name__ == '__main__':
    unittest.main()
