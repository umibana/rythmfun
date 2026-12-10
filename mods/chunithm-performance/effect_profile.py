"""Experimental SDHD 2.50 note-burst profiles. No process hooks or timing changes."""
import argparse
import configparser
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import sys
from dataclasses import dataclass
from itertools import combinations
from datetime import datetime, timezone
from uuid import uuid4

NOTES = 'data/db/NotesEffectTableRecord.bin'
ACRO = 'data/db/AcroartsTableRecord.bin'
CHARA = 'data/db/NotesCharaEffectTableRecord.bin'
PINNED = {
    'bin/chusanApp.exe': 'bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800',
    NOTES: '032c4a6ba86e27605097a59e284b68a8142a0dcc9b2b518088b008c549253809',
    ACRO: '466ee2df715a2802077a88ec730be4ccb8bbcebaf57ce9992b2e9bc8d9b14f7f',
    CHARA: '7dd2151ba86074d0939fbf4584001a2f3632f0b0490f149d015f9b44afc3d094',
}
MODES = ('original', 'reduced', 'off')
# Only resource references in the first eleven columns are eligible.
# Columns 11/12/13 include reaction, judgement text and slide continuity.
COMMON_BURSTS = {23, 27}
AIR_BURSTS = set(range(29, 43))
FAMILIES = frozenset({'tap', 'flick', 'air'})
LAUNCH_HOOK = (b'REM RythmFun selective particles - begin\r\n'
               b'call "%~dp0chuni-particles\\apply-config.cmd"\r\n'
               b'if errorlevel 1 exit /b 1\r\n'
               b'REM RythmFun selective particles - end\r\n')


@dataclass(frozen=True)
class Settings:
    enabled: bool = True
    mode: str = 'reduced'
    families: frozenset = FAMILIES

    @property
    def active_mode(self):
        return self.mode if self.enabled else 'original'


def parse_settings(text):
    config = configparser.ConfigParser(interpolation=None)
    try:
        config.read_string(text)
        allowed = {'particles': {'enabled', 'mode'}, 'families': FAMILIES}
        if config.defaults():
            raise ValueError('DEFAULT settings are not supported')
        for section in config.sections():
            if section not in allowed or set(config[section]) - allowed[section]:
                raise ValueError(f'Unknown INI section/key: {section}')
        enabled = config.getboolean('particles', 'enabled', fallback=True)
        mode = config.get('particles', 'mode', fallback='reduced').strip().lower()
        if mode not in MODES:
            raise ValueError(f'Unknown INI mode: {mode}')
        families = frozenset(name for name in FAMILIES
                             if config.getboolean('families', name, fallback=True))
        return Settings(enabled, mode, families)
    except configparser.Error as error:
        raise ValueError(f'Invalid particle INI: {error}') from error


def patch_launcher(data):
    if LAUNCH_HOOK in data:
        return data
    if b'RythmFun selective particles' in data:
        raise ValueError('Existing launcher hook differs; refusing to duplicate it')
    marker = b'start "AM Daemon"'
    if data.count(marker) != 1 or b'chusanApp.exe' not in data:
        raise ValueError('Unsupported launch.bat layout')
    return data.replace(marker, LAUNCH_HOOK + marker, 1)


def unpatch_launcher(data):
    return data.replace(LAUNCH_HOOK, b'', 1)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def parse_table(data, string_count, field_count):
    """Decode the observed local table format, refusing partial/unknown layouts."""
    offset = 0

    def uint32():
        nonlocal offset
        if offset + 4 > len(data):
            raise ValueError(f'Truncated uint32 at {offset}')
        value = struct.unpack_from('<I', data, offset)[0]
        offset += 4
        return value

    count = uint32()
    minimum = 4 + 4 * string_count + 4 * field_count
    if count > (len(data) - 4) // minimum:
        raise ValueError('Record count exceeds table size')
    rows, ids = [], set()
    for _ in range(count):
        key = uint32()
        if key in ids:
            raise ValueError(f'Duplicate record ID {key}')
        ids.add(key)
        names = []
        for _ in range(string_count):
            size = uint32()
            if size > len(data) - offset:
                raise ValueError('Truncated string')
            try:
                names.append(data[offset:offset + size].decode('utf-8'))
            except UnicodeDecodeError as error:
                raise ValueError('Invalid UTF-8 string') from error
            offset += size
        values_offset = offset
        values = [uint32() for _ in range(field_count)]
        rows.append({'id': key, 'strings': names, 'values': values,
                     'values_offset': values_offset})
    if offset != len(data):
        raise ValueError(f'Unexpected trailing bytes: {len(data) - offset}')
    return rows


def patch_notes(data, mode, families=FAMILIES):
    if mode not in MODES:
        raise ValueError(f'Unknown mode: {mode}')
    if not set(families) <= FAMILIES:
        raise ValueError('Unknown particle family')
    rows = parse_table(data, 2, 14)
    allowed = set()
    if mode != 'original':
        if 'tap' in families:
            allowed.add(23)
        if 'flick' in families:
            allowed.add(27)
    if mode == 'off' and 'air' in families:
        allowed |= AIR_BURSTS
    output, changes = bytearray(data), []
    for row in rows:
        if row['id'] == 17:  # Mine: shared burst may also signal damage.
            continue
        for column, resource in enumerate(row['values'][:11]):
            if resource not in allowed:
                continue
            offset = row['values_offset'] + column * 4
            struct.pack_into('<I', output, offset, 0)
            changes.append({'record_id': row['id'], 'record': row['strings'][0],
                            'column': column, 'before': resource, 'after': 0,
                            'offset': offset})
    return bytes(output), changes


def verify_support(game_root):
    for relative, expected in PINNED.items():
        if relative == NOTES:
            continue  # The installed notes table may already be one of our profiles.
        if digest((game_root / relative).read_bytes()) != expected:
            raise ValueError(f'Unsupported or modified file: {relative}')


def prepare(game_root, output):
    """Generate profiles outside the game; never overwrite an existing package."""
    game_root, output = Path(game_root).resolve(), Path(output).resolve()
    if output == game_root or game_root in output.parents:
        raise ValueError('Prepare output must be outside the game directory')
    verify_support(game_root)
    source = (game_root / NOTES).read_bytes()
    if digest(source) != PINNED[NOTES]:
        raise ValueError('Notes table is not the supported original; restore it first')
    effects = parse_table((game_root / ACRO).read_bytes(), 3, 2)
    rows = parse_table(source, 2, 14)
    resources = {row['id']: row for row in effects}
    # Zero is the game's existing NONE entry, already used by the original table.
    if resources[0]['strings'][0] != 'NONE' or resources[0]['strings'][2] != '':
        raise ValueError('Unexpected NONE resource')
    for row in rows:
        for resource in row['values']:
            if resource not in resources:
                raise ValueError(f'Unknown resource ID: {resource}')
    generated = {mode: patch_notes(source, mode) for mode in MODES}
    inventory = []
    for key in sorted(COMMON_BURSTS | AIR_BURSTS | {24, 25, 26, 28, 44, 45, 60}):
        row = resources[key]
        filename = row['strings'][2]
        asset = game_root / 'data/acroarts' / filename
        inventory.append({'id': key, 'name': row['strings'][0], 'file': filename,
                          'sha256': digest(asset.read_bytes()),
                          'policy': 'common-burst' if key in COMMON_BURSTS else
                                    'air-burst' if key in AIR_BURSTS else 'preserve'})
    manifest = {
        'schema': 1, 'experimental': True, 'gameplay_verified': False,
        'created_utc': datetime.now(timezone.utc).isoformat(),
        'reference_chart': 'Buriki no Dance / MASTER (level unspecified)',
        'pinned_sha256': PINNED, 'resources': inventory,
        'profiles': {mode: {'sha256': digest(data), 'changes': changes}
                     for mode, (data, changes) in generated.items()},
    }
    output.mkdir(parents=True, exist_ok=False)
    for mode, (data, _) in generated.items():
        destination = output / mode / NOTES
        destination.parent.mkdir(parents=True)
        destination.write_bytes(data)
    (output / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    return manifest


def require_game_closed():
    if os.name != 'nt':
        raise ValueError('Applying a profile requires Windows process verification')
    result = subprocess.run(['tasklist', '/FI', 'IMAGENAME eq chusanApp.exe', '/FO', 'CSV', '/NH'],
                            capture_output=True, check=True, timeout=15)
    for row in csv.reader(io.StringIO(result.stdout.decode(errors='replace'))):
        if row and row[0].casefold() == 'chusanapp.exe':
            raise ValueError('Close CHUNITHM before changing profiles')


def apply_profile(game_root, package, mode, families=FAMILIES):
    """Verify exact originals, derive output again, back up, then atomically replace."""
    game_root, package = Path(game_root).resolve(), Path(package).resolve()
    if mode not in MODES:
        raise ValueError(f'Unknown mode: {mode}')
    require_game_closed()
    if mode != 'original':
        verify_support(game_root)
    source = (package / 'original' / NOTES).read_bytes()
    if digest(source) != PINNED[NOTES]:
        raise ValueError('Package original checksum mismatch')
    variants = [patch_notes(source, 'off', frozenset(subset))[0]
                for size in range(4) for subset in combinations(sorted(FAMILIES), size)]
    destination = game_root / NOTES
    current = destination.read_bytes()
    if current not in variants:
        raise ValueError('Unknown installed notes table; refusing to overwrite another mod')
    desired, changes = patch_notes(source, mode, families)
    if current == desired:
        return {'mode': mode, 'changed': False, 'sha256': digest(current)}
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ') + '-' + uuid4().hex[:8]
    backup = game_root / 'chuni-performance-backups' / ('particles-' + stamp)
    backup.mkdir(parents=True, exist_ok=False)
    (backup / 'NotesEffectTableRecord.bin').write_bytes(current)
    if (backup / 'NotesEffectTableRecord.bin').read_bytes() != current:
        raise OSError('Backup verification failed; game table was not changed')
    record = {'mode': mode, 'changed': True, 'file': NOTES,
              'before_sha256': digest(current), 'after_sha256': digest(desired),
              'backup': str(backup), 'gameplay_verified': False,
              'families': sorted(families), 'changes': changes}
    (backup / 'manifest.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
    # Same volume/directory for atomic replacement; no partially written game table.
    handle, temporary = tempfile.mkstemp(prefix='NotesEffectTableRecord-', suffix='.tmp',
                                         dir=destination.parent)
    try:
        with os.fdopen(handle, 'wb') as stream:
            stream.write(desired)
            stream.flush()
            os.fsync(stream.fileno())
        require_game_closed()
        if destination.read_bytes() != current:
            raise ValueError('Notes table changed during installation')
        os.replace(temporary, destination)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    if destination.read_bytes() != desired:
        raise OSError(f'Post-write verification failed; backup: {backup}')
    return record


def apply_ini(game_root, package, config_path):
    settings = parse_settings(Path(config_path).read_text(encoding='utf-8-sig'))
    result = apply_profile(game_root, package, settings.active_mode, settings.families)
    result.update({'enabled': settings.enabled, 'selected_mode': settings.mode,
                   'families': sorted(settings.families), 'config': str(config_path)})
    return result


def atomic_write(path, data):
    handle, temporary = tempfile.mkstemp(prefix=path.name + '-', suffix='.tmp', dir=path.parent)
    try:
        with os.fdopen(handle, 'wb') as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def install(game_root, package):
    """Install startup synchronization. The next launch applies the INI policy."""
    game_root, package = Path(game_root).resolve(), Path(package).resolve()
    require_game_closed()
    verify_support(game_root)
    original = (package / 'original' / NOTES).read_bytes()
    if digest(original) != PINNED[NOTES]:
        raise ValueError('Package original checksum mismatch')
    launch = game_root / 'bin/launch.bat'
    before = launch.read_bytes()
    after = patch_launcher(before)
    folder = game_root / 'bin/chuni-particles'
    if folder.exists():
        raise ValueError('Particle startup files already exist; uninstall the hook before redeploying')
    config = game_root / 'bin/chuni-particles.ini'
    default_path = Path(__file__).with_name('default.ini')
    config_data = config.read_bytes() if config.exists() else default_path.read_bytes()
    parse_settings(config_data.decode('utf-8-sig'))
    python = Path(sys.executable).resolve()
    if not python.is_file() or any(char in str(python) for char in '%!"\r\n'):
        raise ValueError('Python executable cannot be safely embedded in a batch file')
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ') + '-' + uuid4().hex[:8]
    backup = game_root / 'chuni-performance-backups' / ('particles-install-' + stamp)
    backup.mkdir(parents=True)
    (backup / 'launch.bat').write_bytes(before)
    if (backup / 'launch.bat').read_bytes() != before:
        raise OSError('Launcher backup verification failed')
    record = {'backup': str(backup), 'config': str(config), 'launch_before_sha256': digest(before),
              'launch_after_sha256': digest(after), 'gameplay_verified': False,
              'note': 'INI applies automatically before the next game launch'}
    (backup / 'manifest.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
    destination = folder / 'profiles/original' / NOTES
    destination.parent.mkdir(parents=True)
    destination.write_bytes(original)
    (folder / 'effect_profile.py').write_bytes(Path(__file__).read_bytes())
    runner = (f'@echo off\r\n"{python}" "%~dp0effect_profile.py" apply-config '
              '--game-root "%~dp0..\\.." --package "%~dp0profiles" '
              '--config "%~dp0..\\chuni-particles.ini"\r\nexit /b %errorlevel%\r\n')
    # Windows batch files use the current ANSI code page, not UTF-8 with a BOM.
    (folder / 'apply-config.cmd').write_bytes(runner.encode('mbcs' if os.name == 'nt' else 'utf-8'))
    (folder / 'default.ini').write_bytes(default_path.read_bytes())
    if not config.exists():
        config.write_bytes(config_data)
    require_game_closed()
    if launch.read_bytes() != before:
        raise ValueError('Launcher changed during installation; startup hook was not installed')
    atomic_write(launch, after)
    if launch.read_bytes() != after:
        raise OSError(f'Launcher verification failed; backup: {backup}')
    return record


def uninstall(game_root, package):
    """Restore the original table and remove only our startup block; retain backups."""
    game_root = Path(game_root).resolve()
    require_game_closed()
    launch = game_root / 'bin/launch.bat'
    before = launch.read_bytes()
    if LAUNCH_HOOK not in before:
        raise ValueError('Exact particle startup hook not found')
    result = apply_profile(game_root, package, 'original')
    require_game_closed()
    if launch.read_bytes() != before:
        raise ValueError('Launcher changed during removal')
    atomic_write(launch, unpatch_launcher(before))
    result['startup_hook_removed'] = True
    result['note'] = 'INI, helper files and backups retained; no particle changes on future launches'
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    build = commands.add_parser('prepare', help='Create an experimental package outside the game')
    build.add_argument('--game-root', type=Path, required=True)
    build.add_argument('--output', type=Path, required=True)
    apply_command = commands.add_parser('apply', help='Apply/restore a profile with the game closed')
    apply_command.add_argument('--game-root', type=Path, required=True)
    apply_command.add_argument('--package', type=Path, required=True)
    apply_command.add_argument('--mode', choices=MODES, required=True)
    for name in ('apply-config', 'install', 'uninstall'):
        command = commands.add_parser(name)
        command.add_argument('--game-root', type=Path, required=True)
        command.add_argument('--package', type=Path, required=True)
        if name == 'apply-config':
            command.add_argument('--config', type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == 'prepare':
            report = prepare(args.game_root, args.output)
            print(json.dumps({'package': str(args.output), 'experimental': True,
                              'changed_fields': {name: len(profile['changes'])
                                                 for name, profile in report['profiles'].items()}}, indent=2))
        elif args.command == 'apply':
            report = apply_profile(args.game_root, args.package, args.mode)
            report['changed_fields'] = len(report.pop('changes', []))
            print(json.dumps(report, indent=2))
        elif args.command == 'apply-config':
            report = apply_ini(args.game_root, args.package, args.config)
            report['changed_fields'] = len(report.pop('changes', []))
            print(json.dumps(report, indent=2))
        elif args.command == 'install':
            print(json.dumps(install(args.game_root, args.package), indent=2))
        elif args.command == 'uninstall':
            print(json.dumps(uninstall(args.game_root, args.package), indent=2))
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f'Refused: {error}\n')


if __name__ == '__main__':
    main()
