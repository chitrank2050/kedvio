"""Install only the checked release archive member into disposable test state."""
import hashlib
import gzip
import io
import pathlib
import re
import tarfile
import tempfile


MAX_ARCHIVE_BYTES = 64 * 1024 * 1024
MAX_BINARY_BYTES = 32 * 1024 * 1024
MAX_TAR_BYTES = MAX_BINARY_BYTES + 1024 * 1024


def install_archive(archive, checksum):
    """Verify integrity and unpack the official single-file layout without extractall.

    A matching receipt establishes integrity, not publisher authenticity. The caller
    must establish the origin of both inputs before executing the installed bytes.
    """
    archive, checksum = pathlib.Path(archive), pathlib.Path(checksum)
    if archive.stat().st_size > MAX_ARCHIVE_BYTES or checksum.stat().st_size > 1024:
        raise ValueError('Archive or checksum exceeds acceptance limit')
    receipt = checksum.read_text(encoding='ascii').strip()
    match = re.fullmatch(r'([0-9a-fA-F]{64})  ([^\r\n]+)', receipt)
    if not match or match[2] != archive.name:
        raise ValueError('Checksum must identify this exact archive filename')
    # Parse the same verified bytes, avoiding a second read of the source archive.
    with archive.open('rb') as stream:
        data = stream.read(MAX_ARCHIVE_BYTES + 1)
    if len(data) > MAX_ARCHIVE_BYTES:
        raise ValueError('Archive exceeds acceptance limit')
    digest = hashlib.sha256(data).hexdigest()
    if digest != match[1].lower():
        raise ValueError('Archive checksum mismatch')
    # Bound decompression before tarfile interprets PAX/GNU metadata headers.
    with gzip.GzipFile(fileobj=io.BytesIO(data)) as compressed:
        tar_bytes = compressed.read(MAX_TAR_BYTES + 1)
    if len(tar_bytes) > MAX_TAR_BYTES:
        raise ValueError('Decompressed archive exceeds acceptance limit')
    with tarfile.open(fileobj=io.BytesIO(tar_bytes), mode='r:') as package:
        member = package.next()
        if (member is None or member.name != 'kedvio' or not member.isfile()
                or not 0 < member.size <= MAX_BINARY_BYTES):
            raise ValueError('Expected one bounded regular kedvio executable')
        source = package.extractfile(member)
        if source is None:
            raise ValueError('Missing executable contents')
        with source:
            binary_bytes = source.read(MAX_BINARY_BYTES + 1)
        if len(binary_bytes) != member.size or package.next() is not None:
            raise ValueError('Invalid executable size or extra archive members')
    prefix = pathlib.Path(tempfile.mkdtemp(prefix='kedvio-archive-install-'))
    binary = prefix / 'bin' / 'kedvio'
    binary.parent.mkdir()
    binary.write_bytes(binary_bytes)
    binary.chmod(0o700)
    return prefix, {
        'kind': 'checksum_verified_archive',
        'archive': archive.name,
        'archive_sha256': digest,
        'binary_sha256': hashlib.sha256(binary_bytes).hexdigest(),
        'publisher_authenticity': 'not_established_by_checksum',
    }
