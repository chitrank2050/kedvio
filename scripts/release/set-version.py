"""Align release package versions without resolving or changing dependencies (Python 3.11+)."""
import argparse
import pathlib
import re
import sys
import subprocess
import tomllib

VERSION = re.compile(r'(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)', re.ASCII)
FILES = ('Cargo.toml', 'Cargo.lock', 'tools/pack-evaluation/Cargo.lock')


def replace_package(text, section, version):
    pattern = rf'(?ms)^\[{section}\][^\n]*\n(?:(?!^\[).)*'
    matches = []
    for match in re.finditer(pattern, text):
        parsed = tomllib.loads(match.group())['package']
        package = parsed[0] if isinstance(parsed, list) else parsed
        if package.get('name') == 'kedvio':
            matches.append((match, package['version']))
    if len(matches) != 1:
        raise ValueError('expected exactly one kedvio package per version file')
    match, old = matches[0]
    block, count = re.subn(r'(?m)^(version\s*=\s*)"[^"\n]*"', lambda m: m[1] + f'"{version}"', match.group())
    if count != 1:
        raise ValueError('expected one explicit package version field')
    return old, text[:match.start()] + block + text[match.end():]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('version', help='stable release version, optionally prefixed by v')
    parser.add_argument('--root', type=pathlib.Path, default=pathlib.Path(__file__).resolve().parents[2])
    parser.add_argument('--validate', action='store_true', help='validate without writing')
    parser.add_argument('--check-base', help='reject changes other than the version transformation of this git revision')
    args = parser.parse_args()
    version = args.version.removeprefix('v')
    if not VERSION.fullmatch(version):
        parser.error('expected a stable version such as 0.3.2 or v0.3.2')
    try:
        edits = []
        old_versions = []
        for name in FILES:
            path = args.root / name
            if args.check_base:
                source = subprocess.check_output(['git', 'show', f'{args.check_base}:{name}'], cwd=args.root, stderr=subprocess.PIPE)
            else:
                source = path.read_bytes()
            text = source.decode('utf-8')
            tomllib.loads(text)
            old, replacement = replace_package(text, 'package' if name == 'Cargo.toml' else r'\[package\]', version)
            old_versions.append(old)
            edits.append((path, replacement))
        if len(set(old_versions)) != 1:
            raise ValueError('package versions disagree; resolve the conflict before preparing a release')
        current = old_versions[0]
        core = current.split('-', 1)[0].split('+', 1)[0]
        if not VERSION.fullmatch(core):
            raise ValueError('unrecognized current package version')
        target_parts = tuple(map(int, version.split('.')))
        current_parts = tuple(map(int, core.split('.')))
        if target_parts < current_parts or (target_parts == current_parts and current != version and '-' not in current.split('+', 1)[0]):
            raise ValueError('release version cannot downgrade or replace build metadata')
        if args.check_base:
            for path, replacement in edits:
                if path.read_bytes() != replacement.encode('utf-8'):
                    raise ValueError(f'preparation branch contains custom changes in {path.name}; preserving it')
        if not args.validate and not args.check_base:
            for path, replacement in edits:
                path.write_bytes(replacement.encode('utf-8'))
        print(f'Release versions {"validated" if args.validate or args.check_base else "aligned"}: v{version}')
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f'Release preparation failed: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
