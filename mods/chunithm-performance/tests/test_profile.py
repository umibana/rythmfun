import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import effect_profile as mod


def table(rows, strings=2):
    data = bytearray(struct.pack('<I', len(rows)))
    for key, names, values in rows:
        data += struct.pack('<I', key)
        for name in names:
            encoded = name.encode('utf-8')
            data += struct.pack('<I', len(encoded)) + encoded
        data += struct.pack('<' + 'I' * len(values), *values)
    return bytes(data)


class ProfileTests(unittest.TestCase):
    def setUp(self):
        self.tap = [23, 0, 0, 0, 23, 23, 0, 23, 23, 23, 23, 24, 25, 0]
        self.air = [35, 0, 0, 0, 34, 33, 0, 32, 31, 30, 29, 0, 26, 0]
        self.source = table([(0, ['Tap', 'Tap'], self.tap),
                             (7, ['Air', 'Air'], self.air),
                             (5, ['SlideChain', 'SlideChain'], [23] * 11 + [24, 25, 44])])

    def test_original_is_byte_identical(self):
        output, changes = mod.patch_notes(self.source, 'original')
        self.assertEqual(output, self.source)
        self.assertEqual(changes, [])

    def test_reduced_removes_common_bursts_but_preserves_air_and_feedback(self):
        output, changes = mod.patch_notes(self.source, 'reduced')
        self.assertNotEqual(output, self.source)
        rows = mod.parse_table(output, 2, 14)
        self.assertEqual(rows[0]['values'], [0] * 11 + [24, 25, 0])
        self.assertEqual(rows[1]['values'], self.air)
        self.assertEqual(rows[2]['values'], [0] * 11 + [24, 25, 44])
        self.assertEqual(len(changes), 18)

    def test_off_removes_air_bursts_without_remapping_width_or_text(self):
        output, _ = mod.patch_notes(self.source, 'off')
        self.assertEqual(mod.parse_table(output, 2, 14)[1]['values'], [0] * 12 + [26, 0])

    def test_unclassified_resources_and_protected_slots_are_never_changed(self):
        values = [45, 60, 22, 43, 44, 46, 47, 48, 999, 24, 25, 23, 27, 35]
        source = table([(0, ['Tap', 'Tap'], values)])
        self.assertEqual(mod.patch_notes(source, 'off')[0], source)

    def test_flick_burst_is_reduced_but_reaction_is_preserved(self):
        source = table([(14, ['FlickLeft', 'FlickLeft'], [27] * 11 + [28, 25, 0])])
        output, _ = mod.patch_notes(source, 'reduced')
        self.assertEqual(mod.parse_table(output, 2, 14)[0]['values'], [0] * 11 + [28, 25, 0])

    def test_mine_damage_feedback_is_preserved_even_when_sharing_tap_resource(self):
        source = table([(17, ['Mine', 'Mine'], self.tap)])
        self.assertEqual(mod.patch_notes(source, 'off')[0], source)

    def test_patch_changes_only_reported_uint32_fields(self):
        output, changes = mod.patch_notes(self.source, 'off')
        expected = bytearray(self.source)
        for change in changes:
            struct.pack_into('<I', expected, change['offset'], 0)
        self.assertEqual(output, bytes(expected))

    def test_invalid_modes_are_refused(self):
        with self.assertRaises(ValueError):
            mod.patch_notes(self.source, 'reduce-everything')

    def test_truncated_tables_are_refused_at_every_boundary(self):
        for length in range(len(self.source)):
            with self.subTest(length=length), self.assertRaises(ValueError):
                mod.parse_table(self.source[:length], 2, 14)

    def test_trailing_bytes_duplicate_ids_and_bad_utf8_are_refused(self):
        duplicate = table([(1, ['a', 'a'], [0] * 14), (1, ['b', 'b'], [0] * 14)])
        for data in [self.source + b'x', duplicate, self.source.replace(b'Tap', b'\xffap', 1), struct.pack('<I', 0xffffffff)]:
            with self.subTest(data=data[:12]), self.assertRaises(ValueError):
                mod.parse_table(data, 2, 14)

    def test_acroarts_schema_handles_japanese_and_variable_strings(self):
        data = table([(0, ['NONE', '\u7121\u3057', ''], [1, 0]),
                      (23, ['EF_Tap_bomb', 'Tap', 'tap.afb'], [27, 1])])
        rows = mod.parse_table(data, 3, 2)
        self.assertEqual(rows[0]['strings'][1], '\u7121\u3057')
        self.assertEqual(rows[1]['strings'][2], 'tap.afb')
        self.assertEqual(rows[1]['values'], [27, 1])

    def test_unsupported_game_is_refused_before_creating_package(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'game'
            root.mkdir()
            (root / 'bin').mkdir()
            (root / 'bin/chusanApp.exe').write_bytes(b'unknown executable')
            with self.assertRaises(ValueError):
                mod.prepare(root, Path(directory) / 'output')
            self.assertFalse((Path(directory) / 'output').exists())

    def test_disabled_ini_restores_original_and_remembers_selected_mode(self):
        settings = mod.parse_settings('[particles]\nenabled=0\nmode=off\n')
        output, changes = mod.patch_notes(self.source, settings.active_mode, settings.families)
        self.assertEqual(output, self.source)
        self.assertEqual(changes, [])
        self.assertEqual(settings.mode, 'off')

    def test_ini_family_toggles_preserve_tap_but_remove_air(self):
        settings = mod.parse_settings('[particles]\nenabled=1\nmode=off\n[families]\ntap=0\nflick=1\nair=1\n')
        output, _ = mod.patch_notes(self.source, settings.active_mode, settings.families)
        rows = mod.parse_table(output, 2, 14)
        self.assertEqual(rows[0]['values'], self.tap)
        self.assertEqual(rows[1]['values'], [0] * 12 + [26, 0])

    def test_invalid_ini_never_silently_enables_suppression(self):
        for text in ['[particles]\nenabled=maybe', '[particles]\nmode=reducted',
                     '[particles]\nenabeld=0', '[families]\nairs=0',
                     '[unknown]\nenabled=1', '[particles]\nenabled=0\nenabled=1']:
            with self.subTest(text=text), self.assertRaises(ValueError):
                mod.parse_settings(text)

    def test_launcher_hook_is_idempotent_and_runs_before_any_daemon(self):
        original = b'@echo off\r\npushd "%~dp0"\r\nstart "AM Daemon" /min daemon.exe\r\ninject_x86 chusanApp.exe\r\n'
        modified = mod.patch_launcher(original)
        self.assertEqual(mod.patch_launcher(modified), modified)
        self.assertLess(modified.index(b'apply-config.cmd'), modified.index(b'start "AM Daemon"'))
        self.assertIn(b'if errorlevel 1 exit /b 1', modified)
        self.assertEqual(mod.unpatch_launcher(modified), original)

    def test_unknown_launcher_is_refused(self):
        with self.assertRaises(ValueError):
            mod.patch_launcher(b'@echo off\r\nunknown.exe\r\n')


class InstallationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / 'game'
        self.package = Path(self.temp.name) / 'package'
        self.notes = table([(0, ['Tap', 'Tap'], [23] * 11 + [24, 25, 0])])
        self.files = {'bin/chusanApp.exe': b'fixture exe', mod.NOTES: self.notes,
                      mod.ACRO: b'fixture acroarts', mod.CHARA: b'fixture character table'}
        for relative, data in self.files.items():
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        original = self.package / 'original' / mod.NOTES
        original.parent.mkdir(parents=True)
        original.write_bytes(self.notes)
        # Model another supported installation, without bypassing the actual verifier.
        self.pins = patch.dict(mod.PINNED, {key: mod.digest(data) for key, data in self.files.items()})
        self.pins.start()
        self.addCleanup(self.pins.stop)
        self.closed = patch.object(mod, 'require_game_closed')
        self.closed.start()
        self.addCleanup(self.closed.stop)

    def test_install_switch_and_restore_keep_originals_and_backups(self):
        result = mod.apply_profile(self.root, self.package, 'reduced')
        installed = (self.root / mod.NOTES).read_bytes()
        self.assertEqual(mod.parse_table(installed, 2, 14)[0]['values'], [0] * 11 + [24, 25, 0])
        self.assertEqual((Path(result['backup']) / 'NotesEffectTableRecord.bin').read_bytes(), self.notes)
        again = mod.apply_profile(self.root, self.package, 'reduced')
        self.assertFalse(again['changed'])
        mod.apply_profile(self.root, self.package, 'original')
        for relative, data in self.files.items():
            self.assertEqual((self.root / relative).read_bytes(), data)

    def test_another_mod_is_never_overwritten(self):
        unknown = self.notes + b'another mod'
        (self.root / mod.NOTES).write_bytes(unknown)
        with self.assertRaises(ValueError):
            mod.apply_profile(self.root, self.package, 'off')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), unknown)
        self.assertFalse((self.root / 'chuni-performance-backups').exists())

    def test_modified_dependencies_and_corrupt_original_are_refused(self):
        for relative in ['bin/chusanApp.exe', mod.ACRO, mod.CHARA]:
            path = self.root / relative
            path.write_bytes(b'unknown')
            with self.subTest(relative=relative), self.assertRaises(ValueError):
                mod.apply_profile(self.root, self.package, 'reduced')
            path.write_bytes(self.files[relative])
        (self.package / 'original' / mod.NOTES).write_bytes(b'broken original')
        with self.assertRaises(ValueError):
            mod.apply_profile(self.root, self.package, 'reduced')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)

    def test_game_started_during_install_prevents_replacement(self):
        with patch.object(mod, 'require_game_closed', side_effect=[None, ValueError('running')]):
            with self.assertRaises(ValueError):
                mod.apply_profile(self.root, self.package, 'reduced')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)
        self.assertEqual(list((self.root / mod.NOTES).parent.glob('*.tmp')), [])

    def test_failed_replace_retains_original_and_verified_backup(self):
        with patch.object(mod.os, 'replace', side_effect=PermissionError('locked')):
            with self.assertRaises(PermissionError):
                mod.apply_profile(self.root, self.package, 'reduced')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)
        backups = list((self.root / 'chuni-performance-backups').glob('particles-*/NotesEffectTableRecord.bin'))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_bytes(), self.notes)
        self.assertEqual(list((self.root / mod.NOTES).parent.glob('*.tmp')), [])

    def test_switching_family_settings_and_restoring_is_supported(self):
        mod.apply_profile(self.root, self.package, 'off', frozenset({'tap'}))
        mod.apply_profile(self.root, self.package, 'off', frozenset({'air'}))
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)
        mod.apply_profile(self.root, self.package, 'reduced', frozenset({'tap', 'air'}))
        mod.apply_profile(self.root, self.package, 'original')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)

    def test_ini_is_applied_and_master_switch_restores_without_rewriting_preferences(self):
        config = self.root / 'bin/chuni-particles.ini'
        config.write_text('[particles]\nenabled=1\nmode=off\n[families]\ntap=1\n', encoding='utf-8')
        mod.apply_ini(self.root, self.package, config)
        self.assertNotEqual((self.root / mod.NOTES).read_bytes(), self.notes)
        text = '[particles]\nenabled=0\nmode=off\n[families]\ntap=1\n'
        config.write_text(text, encoding='utf-8')
        mod.apply_ini(self.root, self.package, config)
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)
        self.assertEqual(config.read_text(encoding='utf-8'), text)

    def test_deployment_preserves_launcher_and_preferences_and_can_be_removed(self):
        launch = self.root / 'bin/launch.bat'
        original = b'@echo off\r\npushd "%~dp0"\r\nstart "AM Daemon" /min daemon.exe\r\ninject_x86 chusanApp.exe\r\n'
        launch.write_bytes(original)
        config = self.root / 'bin/chuni-particles.ini'
        config.write_text('[particles]\nenabled=0\nmode=off\n', encoding='utf-8')
        result = mod.install(self.root, self.package)
        self.assertEqual((Path(result['backup']) / 'launch.bat').read_bytes(), original)
        self.assertIn(b'apply-config.cmd', launch.read_bytes())
        self.assertEqual(config.read_text(encoding='utf-8'), '[particles]\nenabled=0\nmode=off\n')
        installed_package = self.root / 'bin/chuni-particles/profiles'
        self.assertEqual((installed_package / 'original' / mod.NOTES).read_bytes(), self.notes)
        mod.uninstall(self.root, installed_package)
        self.assertEqual(launch.read_bytes(), original)
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)

    def test_unknown_launcher_refuses_deployment_before_writing_files(self):
        (self.root / 'bin/launch.bat').write_bytes(b'unknown.exe')
        with self.assertRaises(ValueError):
            mod.install(self.root, self.package)
        self.assertFalse((self.root / 'bin/chuni-particles').exists())

    def test_invalid_ini_refuses_without_changing_table(self):
        config = self.root / 'bin/chuni-particles.ini'
        config.write_text('[particles]\nenabled=maybe', encoding='utf-8')
        with self.assertRaises(ValueError):
            mod.apply_ini(self.root, self.package, config)
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)

    def test_restore_remains_possible_after_unrelated_executable_changes(self):
        mod.apply_profile(self.root, self.package, 'reduced')
        (self.root / 'bin/chusanApp.exe').write_bytes(b'new version')
        mod.apply_profile(self.root, self.package, 'original')
        self.assertEqual((self.root / mod.NOTES).read_bytes(), self.notes)


if __name__ == '__main__':
    unittest.main()
