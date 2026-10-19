import io
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import import_majdata as importer


def make_zip(path, members):
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for name, data in members.items():
            archive.writestr(name, data)


class ArchiveTests(unittest.TestCase):
    def test_safe_print_handles_legacy_windows_console_encoding(self):
        stream = io.TextIOWrapper(io.BytesIO(), encoding="cp1252")
        importer._safe_print("deployed: ニッポン笑顔百景 -> 19000", file=stream, flush=True)
        stream.flush()
        self.assertIn(b"deployed:", stream.buffer.getvalue())

    def test_extracts_allowed_files_from_one_parent_and_hashes_contents(self):
        with tempfile.TemporaryDirectory() as tmp:
            one, two = Path(tmp) / "one.zip", Path(tmp) / "two.zip"
            payload = {
                "song/maidata.txt": "&title=Song\n&inote_0=1,2,3\n",
                "song/track.mp3": b"audio",
                "song/bg.jpg": b"image",
                "song/readme.txt": b"ignored",
            }
            make_zip(one, payload)
            make_zip(two, dict(reversed(list(payload.items()))))
            first = importer.read_archive(one)
            second = importer.read_archive(two)
            self.assertEqual(first.content_hash, second.content_hash)
            self.assertEqual(first.maidata, payload["song/maidata.txt"].encode())
            self.assertEqual(first.track, b"audio")
            self.assertEqual(first.bg, b"image")

    def test_rejects_archive_traversal(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "bad.zip"
            make_zip(archive, {"song/maidata.txt": "&title=x", "song/../track.mp3": b"x"})
            with self.assertRaises(importer.ArchiveError):
                importer.read_archive(archive)

    def test_removes_only_whitespace_empty_inote_and_matching_level(self):
        source = (
            "&title=Song\n&first=0.25\n&lv_0=12\n&inote_0=   \n"
            "&lv_1=13\n&inote_1=1,2,3\n&lv_2=14\n&inote_2=\t\n"
        ).encode()
        cleaned, removed = importer.clean_empty_inotes(source)
        text = cleaned.decode()
        self.assertEqual(removed, [0, 2])
        self.assertIn("&first=0.25", text)
        self.assertIn("&inote_1=1,2,3", text)
        self.assertNotIn("&lv_0=", text)
        self.assertNotIn("&inote_0=", text)
        self.assertNotIn("&lv_2=", text)
        self.assertNotIn("&inote_2=", text)

    def test_missing_hold_normalization_is_limited_to_note_tokens_in_inote_sections(self):
        source = ("&title=3[8:1]\n&first=0.25\n&inote_0=1[8:1],3[8:1],"
                  "4b[8:1],5x[8:1],{6[8:1]},7[8:1]`2[8:1]\n"
                  "&inote_1=1-3[8:1],4h[8:1],slidebpm1[8:1]\n")
        converted, count = importer.normalize_missing_hold_h(source.encode())
        text = converted.decode()
        self.assertEqual(count, 6)
        self.assertIn("&title=3[8:1]", text)
        self.assertIn("&first=0.25", text)
        self.assertIn("&inote_0=1h[8:1],3h[8:1],4bh[8:1],5xh[8:1],{6[8:1]},7h[8:1]`2h[8:1]", text)
        self.assertIn("&inote_1=1-3[8:1],4h[8:1],slidebpm1[8:1]", text)

    def test_missing_hold_normalization_handles_multiline_inote_only(self):
        source = "&title=Song\n&inote_0=1,\n3[8:1]\n&first=0.5\n".encode()
        converted, count = importer.normalize_missing_hold_h(source)
        self.assertEqual(count, 1)
        self.assertEqual(converted.decode(), "&title=Song\n&inote_0=1,\n3h[8:1]\n&first=0.5\n")


class AllocationAndStateTests(unittest.TestCase):
    def test_allocates_free_standard_and_dx_music_cue_id_pair(self):
        used = {9000, 19000, 9001, 19002}
        self.assertEqual(importer.allocate_ids(used, is_dx=False), (9003, 9003))
        self.assertEqual(importer.allocate_ids(used, is_dx=True), (19003, 9003))

    def test_journal_deduplicates_by_content_hash_across_archive_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "import-state.json"
            journal = importer.ImportJournal(path)
            journal.record("abc", {"status": "deployed", "id": 9000})
            self.assertEqual(journal.get("abc")["id"], 9000)
            self.assertEqual(json.loads(path.read_text())["imports"]["abc"]["status"], "deployed")

    def test_seed_stage_copies_required_native_jacket_templates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            package = root / "Package"
            native = package / "Sinmai_Data" / "StreamingAssets" / "A000"
            native.mkdir(parents=True)
            (native / "DataConfig.xml").write_text("<DataConfig />", encoding="utf-8")
            for folder, filename in (("jacket", "ui_jacket_000000.ab"),
                                     ("jacket_s", "ui_jacket_000000_s.ab")):
                source = native / "AssetBundleImages" / folder / filename
                source.parent.mkdir(parents=True)
                source.write_bytes(filename.encode())
            work = root / "work" / "fake-game"
            importer.seed_stage(package, work)
            for folder, filename in (("jacket", "ui_jacket_000000.ab"),
                                     ("jacket_s", "ui_jacket_000000_s.ab")):
                copied = work / "Sinmai_Data" / "StreamingAssets" / "A000" / "AssetBundleImages" / folder / filename
                self.assertEqual(copied.read_bytes(), filename.encode())


class DeploymentTests(unittest.TestCase):
    def make_complete_deployment(self, root):
        package = root / "Package"
        c001 = package / "options" / "C001"
        song = c001 / "music" / "music009000"
        song.mkdir(parents=True)
        (song / "Music.xml").write_text(
            "<Music><name><id>9000</id></name><cueName><id>9000</id></cueName>"
            "<notesData><Notes><isEnable>true</isEnable><file><path>009000_00.ma2</path>"
            "</file></Notes></notesData></Music>", encoding="utf-8")
        (song / "009000_00.ma2").write_text("VERSION 1\n", encoding="utf-8")
        audio = c001 / "SoundData"
        audio.mkdir(parents=True)
        (audio / "music009000.acb").write_bytes(b"acb")
        (audio / "music009000.awb").write_bytes(b"awb")
        jackets = c001 / "AssetBundleImages" / "jacket"
        jackets.mkdir(parents=True)
        (jackets / "ui_jacket_009000.ab").write_bytes(b"bundle")
        (jackets / "ui_jacket_009000.jpg").write_bytes(b"image")
        jacket_s = c001 / "AssetBundleImages" / "jacket_s"
        jacket_s.mkdir(parents=True)
        (jacket_s / "ui_jacket_009000_s.ab").write_bytes(b"bundle-s")
        sort = c001 / "music" / "MusicSort.xml"
        sort.write_text("<SerializeSortData><SortList><StringID><id>9000</id><str>x</str>"
                        "</StringID></SortList></SerializeSortData>", encoding="utf-8")
        return package

    def test_pending_exact_deployment_with_sort_entry_is_recoverable(self):
        with tempfile.TemporaryDirectory() as tmp:
            package = self.make_complete_deployment(Path(tmp))
            c001 = package / "options" / "C001"
            self.assertTrue(importer.deployed_import_matches(package, 9000, 9000, True))
            # The existing MusicSort ID is expected after a crash between deploy and journal commit.
            self.assertIn("<id>9000</id>", (c001 / "music" / "MusicSort.xml").read_text())

    def test_deployed_journal_validation_detects_missing_live_asset_or_sort_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            package = self.make_complete_deployment(Path(tmp))
            c001 = package / "options" / "C001"
            self.assertTrue(importer.deployed_import_matches(package, 9000, 9000, True))
            (c001 / "SoundData" / "music009000.awb").unlink()
            self.assertFalse(importer.deployed_import_matches(package, 9000, 9000, True))

    def test_dx_verification_uses_cue_bundle_and_full_music_id_local_image(self):
        with tempfile.TemporaryDirectory() as tmp:
            package = Path(tmp) / "Package"
            c001 = package / "options" / "C001"
            song = c001 / "music" / "music019000"
            song.mkdir(parents=True)
            (song / "019000_00.ma2").write_text("VERSION 1\n", encoding="utf-8")
            (song / "Music.xml").write_text(
                "<Music><name><id>19000</id></name><cueName><id>9000</id></cueName>"
                "<notesData><Notes><isEnable>true</isEnable><file><path>019000_00.ma2</path>"
                "</file></Notes></notesData></Music>", encoding="utf-8")
            audio = c001 / "SoundData"
            audio.mkdir(parents=True)
            (audio / "music009000.acb").write_bytes(b"acb")
            (audio / "music009000.awb").write_bytes(b"awb")
            assets = c001 / "AssetBundleImages"
            jacket = assets / "jacket"
            jacket.mkdir(parents=True)
            (jacket / "ui_jacket_009000.ab").write_bytes(b"cue bundle")
            (jacket / "ui_jacket_019000.jpg").write_bytes(b"full id selection image")
            (jacket / "ui_jacket_009000.jpg").write_bytes(b"cue image")
            jacket_s = assets / "jacket_s"
            jacket_s.mkdir()
            (jacket_s / "ui_jacket_009000_s.ab").write_bytes(b"cue small bundle")
            sort = c001 / "music" / "MusicSort.xml"
            sort.write_text("<SerializeSortData><SortList><StringID><id>19000</id><str>x</str>"
                            "</StringID></SortList></SerializeSortData>", encoding="utf-8")
            self.assertTrue(importer.deployed_import_matches(package, 19000, 9000, True))
            self.assertFalse((jacket / "ui_jacket_019000.ab").exists())
            (c001 / "SoundData" / "music009000.awb").write_bytes(b"awb")
            (c001 / "music" / "MusicSort.xml").write_text("<SerializeSortData><SortList /></SerializeSortData>")
            self.assertFalse(importer.deployed_import_matches(package, 9000, 9000, True))

    def test_appends_music_sort_without_replacing_existing_entries_and_backs_up(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "stage" / "music" / "music009000"
            source.mkdir(parents=True)
            (source / "Music.xml").write_text("<Music />", encoding="utf-8")
            (source / "009000_00.ma2").write_text("VERSION 1", encoding="utf-8")
            source_assets = root / "stage" / "SoundData"
            source_assets.mkdir()
            (source_assets / "music009000.acb").write_bytes(b"acb")
            (source_assets / "music009000.awb").write_bytes(b"awb")
            game = root / "game"
            c001 = game / "options" / "C001"
            (c001 / "music").mkdir(parents=True)
            (c001 / "SoundData").mkdir()
            (c001 / "music" / "MusicSort.xml").write_text(
                "<SerializeSortData><SortList><StringID><id>1</id><str>existing</str></StringID></SortList></SerializeSortData>", encoding="utf-8"
            )
            sort = c001 / "music" / "MusicSort.xml"
            importer.deploy_song(source, source_assets, game, "A900", 9000, 9000,
                                 "<MusicData><name><id>9000</id><str>New Song</str></name></MusicData>")
            text = sort.read_text(encoding="utf-8")
            self.assertIn("<id>1</id>", text)
            self.assertIn("<id>9000</id>", text)
            self.assertIn("<str>existing</str>", text)
            self.assertEqual(len(list(sort.parent.glob("MusicSort.xml.bak.*"))), 1)
            self.assertTrue((c001 / "music" / "music009000" / "009000_00.ma2").exists())
            self.assertTrue(importer.deployment_matches(source, source_assets, None, game, "A900", 9000, 9000))

    def test_collision_rolls_back_partial_deployment_and_keeps_sort_unchanged(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "stage" / "music" / "music009000"
            source.mkdir(parents=True)
            (source / "Music.xml").write_text("<Music />", encoding="utf-8")
            (source / "009000_00.ma2").write_text("VERSION 1", encoding="utf-8")
            source_assets = root / "stage" / "SoundData"
            source_assets.mkdir()
            (source_assets / "music009000.acb").write_bytes(b"acb")
            (source_assets / "music009000.awb").write_bytes(b"awb")
            game = root / "game"
            c001 = game / "options" / "C001"
            (c001 / "music" / "music009000").mkdir(parents=True)
            (c001 / "music" / "music009000" / "sentinel").write_text("keep")
            (c001 / "SoundData").mkdir()
            sort = c001 / "music" / "MusicSort.xml"
            sort.write_text("<SerializeSortData><SortList /></SerializeSortData>", encoding="utf-8")
            with self.assertRaises(importer.DeploymentError):
                importer.deploy_song(source, source_assets, game, "A900", 9000, 9000,
                                     "<MusicData><name><id>9000</id><str>New Song</str></name></MusicData>")
            self.assertEqual(sort.read_text(encoding="utf-8"), "<SerializeSortData><SortList /></SerializeSortData>")
            self.assertEqual((c001 / "music" / "music009000" / "sentinel").read_text(), "keep")
            self.assertFalse((c001 / "SoundData" / "music009000.acb").exists())

    def test_copy_failure_rolls_back_deployed_song_and_preserves_sort(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "stage" / "music" / "music009000"
            source.mkdir(parents=True)
            (source / "Music.xml").write_text("<Music />", encoding="utf-8")
            (source / "009000_00.ma2").write_text("VERSION 1", encoding="utf-8")
            source_assets = root / "stage" / "SoundData"
            source_assets.mkdir()
            (source_assets / "music009000.acb").write_bytes(b"acb")
            (source_assets / "music009000.awb").write_bytes(b"awb")
            game = root / "game"
            c001 = game / "options" / "C001"
            (c001 / "music").mkdir(parents=True)
            (c001 / "SoundData").mkdir()
            sort = c001 / "music" / "MusicSort.xml"
            original_sort = "<SerializeSortData><SortList /></SerializeSortData>"
            sort.write_text(original_sort, encoding="utf-8")
            real_copy2 = importer.shutil.copy2
            count = 0

            def fail_on_audio_copy(src, dst, *args, **kwargs):
                nonlocal count
                count += 1
                if count == 4:
                    raise OSError("simulated audio copy error")
                return real_copy2(src, dst, *args, **kwargs)

            with patch.object(importer.shutil, "copy2", side_effect=fail_on_audio_copy):
                with self.assertRaises(importer.DeploymentError):
                    importer.deploy_song(source, source_assets, game, "A900", 9000, 9000,
                                         "<MusicData><name><id>9000</id><str>New Song</str></name></MusicData>")
            self.assertEqual(sort.read_text(encoding="utf-8"), original_sort)
            self.assertFalse((c001 / "music" / "music009000").exists())
            self.assertFalse((c001 / "SoundData" / "music009000.acb").exists())
            self.assertEqual(list(c001.glob("music/MusicSort.xml.bak.*")), [])


if __name__ == "__main__":
    unittest.main()
