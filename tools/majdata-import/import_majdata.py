#!/usr/bin/env python3
"""Batch import majdata ZIP archives through a local MaiChartManager backend.

The importer stages every conversion outside the live game's StreamingAssets,
validates it, then deploys the verified result into options/C001 transactionally.
Only Python's standard library is required.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
import xml.etree.ElementTree as ET
import zipfile
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Any, Iterable


ALLOWED_AUDIO = {".mp3", ".wav", ".ogg"}
ALLOWED_IMAGES = {".jpg", ".jpeg", ".png"}
MUSIC_ID_RE = re.compile(r"^music(\d{5,6})$", re.IGNORECASE)
ASSET_ID_RE = re.compile(r"(?:music|ui_jacket_)(\d{5,6})", re.IGNORECASE)
LISTEN_RE = re.compile(r"Now listening on:\s+(https?://\S+)", re.IGNORECASE)


def _safe_print(*values: Any, file: Any = None, flush: bool = False) -> None:
    """Console output must never change an already completed import's status."""
    stream = file or sys.stdout
    try:
        print(*values, file=stream, flush=flush)
    except UnicodeEncodeError:
        encoding = getattr(stream, "encoding", None) or "utf-8"
        safe = " ".join(str(value) for value in values).encode(encoding, errors="replace").decode(encoding, errors="replace")
        print(safe, file=stream, flush=flush)


class ArchiveError(ValueError):
    pass


class DeploymentError(RuntimeError):
    pass


class BackendError(RuntimeError):
    def __init__(self, message: str, messages: Any = None):
        super().__init__(message)
        self.messages = messages


@dataclass
class ArchiveData:
    path: Path
    content_hash: str
    maidata: bytes
    track: bytes
    track_name: str
    bg: bytes | None
    bg_name: str | None


def read_archive(path: Path) -> ArchiveData:
    """Read only safe, same-directory maidata/track/bg payloads from a ZIP."""
    try:
        with zipfile.ZipFile(path) as archive:
            selected: dict[str, tuple[str, bytes]] = {}
            selected_parent: str | None = None
            seen_members: set[str] = set()
            for info in archive.infolist():
                if info.is_dir():
                    continue
                raw = info.filename.replace("\\", "/")
                posix = PurePosixPath(raw)
                if posix.is_absolute() or re.match(r"^[A-Za-z]:", raw):
                    raise ArchiveError(f"unsafe absolute ZIP member: {info.filename}")
                if any(part in ("..", ".") for part in posix.parts):
                    raise ArchiveError(f"unsafe ZIP traversal: {info.filename}")
                if not posix.parts:
                    continue
                basename = posix.name.casefold()
                category = None
                if basename == "maidata.txt":
                    category = "maidata"
                elif basename.startswith("track") and Path(basename).suffix in ALLOWED_AUDIO:
                    category = "track"
                elif basename.startswith("bg") and Path(basename).suffix in ALLOWED_IMAGES:
                    category = "bg"
                if category is None:
                    continue
                parent = "/".join(posix.parts[:-1])
                if selected_parent is None:
                    selected_parent = parent
                elif selected_parent != parent:
                    raise ArchiveError("maidata, track, and bg must share one ZIP parent directory")
                if category in selected:
                    raise ArchiveError(f"multiple {category} files in ZIP")
                if info.file_size > 512 * 1024 * 1024:
                    raise ArchiveError(f"ZIP member is too large: {info.filename}")
                data = archive.read(info)
                selected[category] = (posix.name, data)
                seen_members.add(info.filename)
    except (zipfile.BadZipFile, OSError, RuntimeError) as exc:
        raise ArchiveError(f"cannot read ZIP: {exc}") from exc

    if "maidata" not in selected:
        raise ArchiveError("missing maidata.txt")
    if "track" not in selected:
        raise ArchiveError("missing track.mp3/.wav/.ogg")
    maidata = selected["maidata"][1]
    try:
        maidata.decode("utf-8-sig")
    except UnicodeDecodeError as exc:
        raise ArchiveError("maidata.txt is not UTF-8") from exc
    digest = hashlib.sha256()
    for name in sorted(selected):
        data = selected[name][1]
        digest.update(name.encode("ascii") + b"\0")
        digest.update(len(data).to_bytes(8, "big"))
        digest.update(hashlib.sha256(data).digest())
    bg_entry = selected.get("bg")
    return ArchiveData(
        path=path,
        content_hash=digest.hexdigest(),
        maidata=maidata,
        track=selected["track"][1],
        track_name=selected["track"][0],
        bg=bg_entry[1] if bg_entry else None,
        bg_name=bg_entry[0] if bg_entry else None,
    )


_DIRECTIVE_RE = re.compile(r"^\s*&([A-Za-z][A-Za-z0-9_]*)\s*=")
_INOTE_RE = re.compile(r"^\s*&inote_(\d+)\s*=", re.IGNORECASE)
_LV_RE = re.compile(r"^\s*&lv_(\d+)\s*=", re.IGNORECASE)
_MISSING_HOLD_H_RE = re.compile(r"(^|[,/`}])([ \t\r\n]*)([1-8][bx]*)(?=\[)", re.MULTILINE)


def clean_empty_inotes(maidata: bytes) -> tuple[bytes, list[int]]:
    """Drop only inote sections whose full (possibly multiline) value is blank."""
    text = maidata.decode("utf-8-sig")
    lines = text.splitlines(keepends=True)
    remove: set[int] = set()
    removed: list[int] = []
    for index, line in enumerate(lines):
        match = _INOTE_RE.match(line)
        if not match:
            continue
        slot = int(match.group(1))
        value = line[match.end():]
        end = index + 1
        while end < len(lines) and not _DIRECTIVE_RE.match(lines[end]):
            value += lines[end]
            end += 1
        if not value.strip():
            remove.add(index)
            remove.update(range(index + 1, end))
            removed.append(slot)
            for lv_index, lv_line in enumerate(lines):
                lv_match = _LV_RE.match(lv_line)
                if lv_match and int(lv_match.group(1)) == slot:
                    remove.add(lv_index)
    cleaned = "".join(line for i, line in enumerate(lines) if i not in remove)
    return cleaned.encode("utf-8"), removed


def has_nonempty_inote(maidata: bytes) -> bool:
    lines = maidata.decode("utf-8-sig").splitlines()
    for index, line in enumerate(lines):
        match = _INOTE_RE.match(line)
        if not match:
            continue
        value = line[match.end():]
        end = index + 1
        while end < len(lines) and not _DIRECTIVE_RE.match(lines[end]):
            value += lines[end]
            end += 1
        if value.strip():
            return True
    return False


def normalize_missing_hold_h(maidata: bytes) -> tuple[bytes, int]:
    """Add omitted `h` only to hold heads inside inote section values."""
    lines = maidata.decode("utf-8-sig").splitlines(keepends=True)
    total = 0
    index = 0
    while index < len(lines):
        directive = _INOTE_RE.match(lines[index])
        if not directive:
            index += 1
            continue
        end = index + 1
        while end < len(lines) and not _DIRECTIVE_RE.match(lines[end]):
            end += 1
        value = lines[index][directive.end():] + "".join(lines[index + 1:end])
        normalized, count = _MISSING_HOLD_H_RE.subn(lambda match: match.group(1) + match.group(2) + match.group(3) + "h", value)
        if count:
            lines[index] = lines[index][:directive.end()] + normalized
            del lines[index + 1:end]
            total += count
        index = end
    return "".join(lines).encode("utf-8"), total


def allocate_ids(used_ids: set[int], is_dx: bool) -> tuple[int, int]:
    """Return (music ID, cue ID); reserve the documented 9000/19000 bands."""
    for cue_id in range(9000, 9999):
        paired_dx_id = cue_id + 10000
        music_id = paired_dx_id if is_dx else cue_id
        if cue_id not in used_ids and paired_dx_id not in used_ids:
            return music_id, cue_id
    raise RuntimeError("no free IDs remain in the 9000-9998 allocation band")


def _add_numeric_ids(ids: set[int], path: Path) -> None:
    for match in ASSET_ID_RE.finditer(path.name):
        ids.add(int(match.group(1)))


def scan_used_ids(package: Path) -> set[int]:
    """Conservatively reserve music/cue IDs found in native and custom assets."""
    ids: set[int] = set()
    roots = [package / "Sinmai_Data" / "StreamingAssets", package / "options"]
    for root in roots:
        if not root.exists():
            continue
        for path in root.rglob("*"):
            _add_numeric_ids(ids, path)
            match = MUSIC_ID_RE.match(path.name)
            if match:
                ids.add(int(match.group(1)))
            if path.is_file() and path.name.casefold() == "music.xml":
                try:
                    xml = ET.parse(path).getroot()
                    music_id = xml.findtext("./name/id")
                    cue_id = xml.findtext("./cueName/id")
                    for value in (music_id, cue_id):
                        if value and value.isdigit():
                            ids.add(int(value))
                except (ET.ParseError, OSError):
                    # A malformed unrelated XML must not make the whole batch unusable.
                    pass
            elif path.is_file() and path.name.casefold() == "musicsort.xml":
                try:
                    root_xml = ET.parse(path).getroot()
                    for item in root_xml.findall("./SortList/StringID/id"):
                        if item.text and item.text.strip().isdigit():
                            ids.add(int(item.text.strip()))
                except (ET.ParseError, OSError):
                    pass
    return ids


class ImportJournal:
    def __init__(self, path: Path):
        self.path = path
        self.data: dict[str, Any] = {"version": 1, "imports": {}}
        if path.exists():
            try:
                loaded = json.loads(path.read_text(encoding="utf-8"))
                if isinstance(loaded, dict) and isinstance(loaded.get("imports"), dict):
                    self.data = loaded
            except (OSError, json.JSONDecodeError):
                raise RuntimeError(f"journal is unreadable; preserve it for recovery: {path}")

    def get(self, content_hash: str) -> dict[str, Any] | None:
        return self.data["imports"].get(content_hash)

    def record(self, content_hash: str, entry: dict[str, Any]) -> None:
        self.data["imports"][content_hash] = entry
        atomic_write_text(self.path, json.dumps(self.data, ensure_ascii=False, indent=2) + "\n")


def atomic_write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + f".tmp-{uuid.uuid4().hex}")
    temp.write_text(text, encoding="utf-8", newline="")
    os.replace(temp, path)


def _sort_entry(sort_xml: str, music_id: int, title: str) -> str:
    try:
        root = ET.fromstring(sort_xml)
    except ET.ParseError as exc:
        raise DeploymentError(f"MusicSort.xml is malformed: {exc}") from exc
    sort_list = root.find("SortList")
    if sort_list is None:
        raise DeploymentError("MusicSort.xml has no SortList")
    for item in sort_list.findall("StringID"):
        if item.findtext("id", "").strip() == str(music_id):
            raise DeploymentError(f"MusicSort.xml already contains music ID {music_id}")
    entry = f"  <StringID>\n      <id>{music_id}</id>\n      <str>{_xml_escape(title)}</str>\n    </StringID>\n  "
    marker = "</SortList>"
    pos = sort_xml.rfind(marker)
    if pos < 0:
        raise DeploymentError("MusicSort.xml closing SortList tag was not found")
    before = sort_xml[:pos]
    newline = "\r\n" if "\r\n" in sort_xml else "\n"
    entry = entry.replace("\n", newline)
    return before.rstrip() + newline + entry + sort_xml[pos:]


def _xml_escape(text: str) -> str:
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def _verify_song(song_dir: Path, music_id: int, cue_id: int) -> tuple[str, int]:
    xml_path = song_dir / "Music.xml"
    if not xml_path.is_file():
        raise DeploymentError("staged Music.xml is missing")
    try:
        root = ET.parse(xml_path).getroot()
    except ET.ParseError as exc:
        raise DeploymentError(f"staged Music.xml is malformed: {exc}") from exc
    title = root.findtext("./name/str", "").strip()
    if not title:
        title = root.findtext("./sortName", "").strip()
    if not title:
        raise DeploymentError("staged music title is empty")
    if root.findtext("./name/id") != str(music_id):
        raise DeploymentError("staged Music.xml music ID mismatch")
    if root.findtext("./cueName/id") != str(cue_id):
        raise DeploymentError("staged Music.xml cue ID mismatch")
    notes_data = root.find("./notesData")
    if notes_data is None:
        raise DeploymentError("staged Music.xml notesData is missing")
    enabled = 0
    for index, notes in enumerate(notes_data.findall("Notes")):
        if notes.findtext("isEnable", "false").casefold() != "true":
            continue
        if index > 4:
            raise DeploymentError(f"enabled chart slot {index} is unsupported")
        chart_rel = notes.findtext("./file/path", "")
        chart_path = Path(chart_rel)
        if chart_path.is_absolute() or len(chart_path.parts) != 1 or ".." in chart_path.parts:
            raise DeploymentError(f"unsafe chart path in Music.xml: {chart_rel}")
        chart_file = song_dir / chart_path.name
        if not chart_file.is_file() or chart_file.stat().st_size <= 0:
            raise DeploymentError(f"enabled chart file is missing or empty: {chart_rel}")
        content = chart_file.read_text(encoding="utf-8-sig", errors="replace")
        if not content.lstrip().startswith("VERSION"):
            raise DeploymentError(f"enabled chart has an invalid MA2 header: {chart_rel}")
        enabled += 1
    if enabled == 0:
        raise DeploymentError("staged music has no enabled nonempty chart")
    return title, enabled


def _copy_targets(song_dir: Path, audio_dir: Path, bg_file: Path | None, music_id: int, cue_id: int) -> list[tuple[Path, Path]]:
    pairs: list[tuple[Path, Path]] = [(song_dir, Path("music") / f"music{music_id:06d}")]
    for suffix in (".acb", ".awb"):
        source = audio_dir / f"music{cue_id:06d}{suffix}"
        if source.exists():
            pairs.append((source, Path("SoundData") / source.name))
    jacket_root = audio_dir.parent / "AssetBundleImages"
    for folder in ("jacket", "jacket_s"):
        jacket_dir = jacket_root / folder
        if jacket_dir.is_dir():
            for path in jacket_dir.glob(f"ui_jacket_{cue_id:06d}*"):
                if path.suffix.casefold() == ".ab":
                    pairs.append((path, Path("AssetBundleImages") / folder / path.name))
    if bg_file and bg_file.exists():
        extension = bg_file.suffix.lower()
        if extension == ".jpeg":
            extension = ".jpg"  # Same JPEG bytes, AquaMai's local selector recognizes .jpg.
        pairs.append((bg_file, Path("AssetBundleImages") / "jacket" / f"ui_jacket_{music_id:06d}{extension}"))
        if cue_id != music_id:
            pairs.append((bg_file, Path("AssetBundleImages") / "jacket" / f"ui_jacket_{cue_id:06d}{extension}"))
    # Standard songs have identical full and cue IDs, so they intentionally target one image.
    unique: dict[Path, Path] = {}
    for source, relative in pairs:
        if relative in unique:
            if unique[relative] != source:
                raise DeploymentError(f"conflicting staged assets for {relative}")
            continue
        unique[relative] = source
    pairs = [(source, relative) for relative, source in unique.items()]
    audio_extensions = {rel.suffix.casefold() for _, rel in pairs if rel.parts[0] == "SoundData"}
    if not {".acb", ".awb"}.issubset(audio_extensions):
        raise DeploymentError("staged ACB/AWB audio pair is incomplete")
    return pairs


def deployment_matches(song_dir: Path, audio_dir: Path, bg_file: Path | None, game_root: Path,
                       asset_dir: str, music_id: int, cue_id: int) -> bool:
    try:
        pairs = _copy_targets(song_dir, audio_dir, bg_file, music_id, cue_id)
        target_root = game_root / "options" / "C001"
        for source, relative in pairs:
            dest = target_root / relative
            if source.is_dir():
                if not dest.is_dir():
                    return False
                for file in source.rglob("*"):
                    if file.is_file():
                        other = dest / file.relative_to(source)
                        if not other.is_file() or _sha256_file(file) != _sha256_file(other):
                            return False
            elif not dest.is_file() or _sha256_file(source) != _sha256_file(dest):
                return False
        sort_path = target_root / "music" / "MusicSort.xml"
        if not sort_path.is_file():
            return False
        sort_root = ET.parse(sort_path).getroot()
        if not any(item.findtext("id", "").strip() == str(music_id)
                   for item in sort_root.findall("./SortList/StringID")):
            return False
        return True
    except (OSError, ET.ParseError):
        return False


def deployed_import_matches(package: Path, music_id: int, cue_id: int,
                            bg_expected: bool | None = None) -> bool:
    """Validate an already-journaled live import before treating it as a duplicate."""
    root = package / "options" / "C001"
    song = root / "music" / f"music{music_id:06d}"
    try:
        xml_path = song / "Music.xml"
        music_xml = ET.parse(xml_path).getroot()
        if music_xml.findtext("./name/id") != str(music_id):
            return False
        if music_xml.findtext("./cueName/id") != str(cue_id):
            return False
        enabled = 0
        notes_data = music_xml.find("./notesData")
        if notes_data is None:
            return False
        for index, notes in enumerate(notes_data.findall("Notes")):
            if notes.findtext("isEnable", "false").casefold() != "true":
                continue
            if index > 4:
                return False
            rel = notes.findtext("./file/path", "")
            chart = Path(rel)
            if chart.is_absolute() or len(chart.parts) != 1 or ".." in chart.parts:
                return False
            chart_path = song / chart.name
            if not chart_path.is_file() or chart_path.stat().st_size == 0:
                return False
            if not chart_path.read_text(encoding="utf-8-sig", errors="replace").lstrip().startswith("VERSION"):
                return False
            enabled += 1
        if enabled == 0:
            return False
        for suffix in (".acb", ".awb"):
            audio = root / "SoundData" / f"music{cue_id:06d}{suffix}"
            if not audio.is_file() or audio.stat().st_size == 0:
                return False
        jacket_root = root / "AssetBundleImages"
        jackets = jacket_root / "jacket"
        # MCM creates bundle assets under cueID; AquaMai selects the local image by full musicID.
        if bg_expected is True:
            if not (jackets / f"ui_jacket_{cue_id:06d}.ab").is_file():
                return False
            if not (jacket_root / "jacket_s" / f"ui_jacket_{cue_id:06d}_s.ab").is_file():
                return False
        # The full-ID image is the local selection jacket.  DX also gets a cue-ID
        # image because the audio catalogue addresses the cue separately.
        images = [jackets / f"ui_jacket_{music_id:06d}{ext}" for ext in (".jpg", ".png")]
        if cue_id != music_id:
            images.extend(jackets / f"ui_jacket_{cue_id:06d}{ext}" for ext in (".jpg", ".png"))
        if bg_expected is True:
            for ident in {music_id, cue_id}:
                if not any((jackets / f"ui_jacket_{ident:06d}{ext}").is_file()
                           and (jackets / f"ui_jacket_{ident:06d}{ext}").stat().st_size > 0
                           for ext in (".jpg", ".png")):
                    return False
        if bg_expected is None:
            for path in images:
                if path.exists() and path.stat().st_size == 0:
                    return False
        sort_path = root / "music" / "MusicSort.xml"
        sort_root = ET.parse(sort_path).getroot()
        return any(item.findtext("id", "").strip() == str(music_id)
                   for item in sort_root.findall("./SortList/StringID"))
    except (OSError, ET.ParseError, ValueError):
        return False


def deploy_song(song_dir: Path, audio_dir: Path, game_root: Path, asset_dir: str,
                music_id: int, cue_id: int, music_xml: str,
                bg_file: Path | None = None) -> None:
    """Deploy one verified stage song to C001, rolling back on any collision/error."""
    target_root = game_root / "options" / "C001"
    sort_path = target_root / "music" / "MusicSort.xml"
    if not sort_path.is_file():
        raise DeploymentError(f"C001 MusicSort.xml is missing: {sort_path}")
    try:
        xml = ET.fromstring(music_xml)
    except ET.ParseError as exc:
        raise DeploymentError(f"stage Music.xml is malformed: {exc}") from exc
    title = xml.findtext("./name/str", "").strip() or xml.findtext("./sortName", "").strip()
    if not title:
        raise DeploymentError("stage Music.xml has no title")
    new_sort = _sort_entry(sort_path.read_text(encoding="utf-8-sig"), music_id, title)
    pairs = _copy_targets(song_dir, audio_dir, bg_file, music_id, cue_id)
    destinations = [target_root / relative for _, relative in pairs]
    resolved_root = target_root.resolve()
    for destination in destinations:
        resolved = destination.resolve()
        if resolved != resolved_root and resolved_root not in resolved.parents:
            raise DeploymentError(f"refusing deployment outside C001: {destination}")
    if len(set(destinations)) != len(destinations):
        raise DeploymentError("duplicate deployment paths within song")
    for destination in destinations:
        if destination.exists():
            raise DeploymentError(f"deployment path already exists: {destination}")

    backup = sort_path.with_name(f"MusicSort.xml.bak.{time.strftime('%Y%m%d-%H%M%S')}-{uuid.uuid4().hex[:6]}")
    created: list[Path] = []
    temp_paths: list[Path] = []
    try:
        shutil.copy2(sort_path, backup)
        for source, destination in zip((pair[0] for pair in pairs), destinations):
            destination.parent.mkdir(parents=True, exist_ok=True)
            temp = destination.with_name(destination.name + f".importing-{uuid.uuid4().hex}")
            temp_paths.append(temp)
            if source.is_dir():
                shutil.copytree(source, temp)
            else:
                shutil.copy2(source, temp)
            os.replace(temp, destination)
            created.append(destination)
        atomic_write_text(sort_path, new_sort)
    except Exception as exc:
        for temp in temp_paths:
            if temp.is_dir():
                shutil.rmtree(temp, ignore_errors=True)
            else:
                temp.unlink(missing_ok=True)
        for destination in reversed(created):
            resolved = destination.resolve()
            if resolved != resolved_root and resolved_root not in resolved.parents:
                raise DeploymentError(f"rollback path escaped C001: {destination}")
            if destination.is_dir():
                shutil.rmtree(destination, ignore_errors=True)
            else:
                destination.unlink(missing_ok=True)
        if backup.exists():
            shutil.copy2(backup, sort_path)
            backup.unlink(missing_ok=True)
        raise DeploymentError(f"deployment rolled back: {exc}") from exc


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def _multipart(fields: dict[str, str], files: dict[str, tuple[str, bytes, str]]) -> tuple[bytes, str]:
    boundary = "----MCM" + uuid.uuid4().hex
    chunks: list[bytes] = []
    for name, value in fields.items():
        chunks.extend([f"--{boundary}\r\n".encode(),
                       f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode(),
                       value.encode("utf-8"), b"\r\n"])
    for name, (filename, data, content_type) in files.items():
        safe_name = filename.replace('"', "")
        chunks.extend([f"--{boundary}\r\n".encode(),
                       f'Content-Disposition: form-data; name="{name}"; filename="{safe_name}"\r\n'.encode(),
                       f"Content-Type: {content_type}\r\n\r\n".encode(), data, b"\r\n"])
    chunks.append(f"--{boundary}--\r\n".encode())
    return b"".join(chunks), f"multipart/form-data; boundary={boundary}"


class McmClient:
    def __init__(self, base_url: str, timeout: int = 120):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout

    def request(self, method: str, path: str, *, data: bytes | None = None,
                content_type: str | None = None) -> Any:
        headers = {"Accept": "application/json"}
        if content_type:
            headers["Content-Type"] = content_type
        req = urllib.request.Request(self.base_url + path, data=data, method=method, headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as response:
                body = response.read()
        except (urllib.error.URLError, TimeoutError) as exc:
            raise BackendError(f"{method} {path}: {exc}") from exc
        if not body:
            return None
        try:
            return json.loads(body.decode("utf-8-sig"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            return body.decode("utf-8", errors="replace")

    def set_game_path(self, game_path: Path) -> None:
        body = json.dumps(str(game_path)).encode("utf-8")
        self.request("POST", "/MaiChartManagerServlet/SetGamePathApi?save=false", data=body,
                     content_type="application/json")
        self.request("POST", "/MaiChartManagerServlet/InitializeGameDataApi")

    def get_game_path(self) -> str | None:
        result = self.request("GET", "/MaiChartManagerServlet/GetGamePathApi")
        return result if isinstance(result, str) else None

    def check_chart(self, maidata: bytes) -> dict[str, Any]:
        body, content_type = _multipart({}, {"file": ("maidata.txt", maidata, "text/plain")})
        result = self.request("POST", "/MaiChartManagerServlet/ImportChartCheckApi", data=body,
                              content_type=content_type)
        if not isinstance(result, dict):
            raise BackendError(f"ImportChartCheck returned unexpected response: {result!r}")
        return result

    def add_music(self, music_id: int, asset_dir: str) -> None:
        result = self.request("POST", f"/MaiChartManagerServlet/AddMusicApi/{urllib.parse.quote(asset_dir)}/{music_id}")
        if result:
            raise BackendError(f"AddMusic failed: {result}")

    def import_chart(self, music_id: int, maidata: bytes, asset_dir: str,
                     genre_id: int, add_version_id: int, version: int) -> dict[str, Any]:
        fields = {"id": str(music_id), "ignoreLevelNum": "false", "addVersionId": str(add_version_id),
                  "genreId": str(genre_id), "version": str(version), "assetDir": asset_dir,
                  "shift": "Legacy", "debug": "false"}
        body, content_type = _multipart(fields, {"file": ("maidata.txt", maidata, "text/plain")})
        result = self.request("POST", "/MaiChartManagerServlet/ImportChartApi", data=body,
                              content_type=content_type)
        if not isinstance(result, dict):
            raise BackendError(f"ImportChart returned unexpected response: {result!r}")
        return result

    def set_audio(self, music_id: int, asset_dir: str, track_name: str, track: bytes, padding: float) -> None:
        body, content_type = _multipart({"padding": format(padding, ".9g"), "ignoreGapless": "false"},
                                        {"file": (track_name, track, "application/octet-stream")})
        self.request("PUT", f"/MaiChartManagerServlet/SetAudioApi/{urllib.parse.quote(asset_dir)}/{music_id}",
                     data=body, content_type=content_type)

    def set_jacket(self, music_id: int, asset_dir: str, bg_name: str, bg: bytes) -> None:
        body, content_type = _multipart({}, {"file": (bg_name, bg, "application/octet-stream")})
        result = self.request("PUT", f"/MaiChartManagerServlet/SetMusicJacketApi/{urllib.parse.quote(asset_dir)}/{music_id}",
                              data=body, content_type=content_type)
        if result:
            raise BackendError(f"SetMusicJacket failed: {result}")


class OwnedBackend:
    def __init__(self, executable: Path):
        self.executable = executable
        self.process: subprocess.Popen[str] | None = None
        self.url: str | None = None
        self.lines: queue.Queue[str] = queue.Queue()

    def __enter__(self) -> str:
        flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
        self.process = subprocess.Popen([str(self.executable), "debug"], stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace",
                                        creationflags=flags, cwd=str(self.executable.parent))
        def pump() -> None:
            assert self.process and self.process.stdout
            for line in self.process.stdout:
                self.lines.put(line.rstrip())
        threading.Thread(target=pump, daemon=True).start()
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                break
            try:
                line = self.lines.get(timeout=0.2)
            except queue.Empty:
                continue
            match = LISTEN_RE.search(line)
            if match:
                self.url = match.group(1).rstrip("/;,. )")
                return self.url
        self.stop()
        raise BackendError("MaiChartManager debug backend did not announce a listening URL within 60 seconds")

    def stop(self) -> None:
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        self.stop()


def _has_running_game() -> bool:
    if os.name != "nt":
        return False
    try:
        result = subprocess.run(["tasklist", "/FI", "IMAGENAME eq Sinmai.exe", "/FO", "CSV", "/NH"],
                                capture_output=True, text=True, timeout=10, check=False)
        return "sinmai.exe" in result.stdout.casefold()
    except (OSError, subprocess.SubprocessError):
        raise RuntimeError("could not verify Sinmai.exe process state; refusing live deployment")


def _copy_tree_if_exists(source: Path, dest: Path) -> None:
    if source.is_dir():
        shutil.copytree(source, dest, dirs_exist_ok=True)


def seed_stage(package: Path, game_root: Path) -> None:
    """Create minimal isolated game data and MCM classification assets."""
    streaming = game_root / "Sinmai_Data" / "StreamingAssets"
    a000 = streaming / "A000"
    a900 = streaming / "A900"
    a000.mkdir(parents=True, exist_ok=True)
    a900.mkdir(parents=True, exist_ok=True)
    data_config = package / "Sinmai_Data" / "StreamingAssets" / "A000" / "DataConfig.xml"
    if not data_config.is_file():
        raise RuntimeError(f"missing game DataConfig.xml: {data_config}")
    shutil.copy2(data_config, a000 / "DataConfig.xml")
    # MCM's jacket converter uses the game's blank bundle as an AssetBundle template.
    native_assets = package / "Sinmai_Data" / "StreamingAssets" / "A000" / "AssetBundleImages"
    for folder, filename in (("jacket", "ui_jacket_000000.ab"),
                             ("jacket_s", "ui_jacket_000000_s.ab")):
        template = native_assets / folder / filename
        if not template.is_file():
            raise RuntimeError(f"missing native jacket AssetBundle template: {template}")
        target = a000 / "AssetBundleImages" / folder / filename
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(template, target)
    custom = package / "options" / "C001"
    genre_source = custom / "musicGenre"
    _copy_tree_if_exists(genre_source, a900 / "musicGenre")
    game_a000 = package / "Sinmai_Data" / "StreamingAssets" / "A000"
    _copy_tree_if_exists(game_a000 / "musicVersion", a900 / "musicVersion")
    # Include only the target version XML if present; other category tables are unnecessary.
    version_root = a900 / "musicVersion"
    for child in list(version_root.iterdir()) if version_root.exists() else []:
        if "000022" not in child.name:
            if child.is_dir():
                shutil.rmtree(child)
            else:
                child.unlink()
    for folder in ("music", "SoundData", "AssetBundleImages"):
        (a900 / folder).mkdir(exist_ok=True)


def _stage_validated_song(client: McmClient, data: ArchiveData, cleaned: bytes,
                          check: dict[str, Any], game_root: Path, work_dir: Path,
                          used_ids: set[int], package: Path) -> dict[str, Any]:
    if check.get("accept") is not True:
        messages = [e.get("message", "") for e in check.get("errors", []) if isinstance(e, dict)]
        raise BackendError("chart validation rejected: " + " | ".join(messages))
    is_dx = bool(check.get("isDx", False))
    music_id, cue_id = allocate_ids(used_ids, is_dx)
    used_ids.update((music_id, cue_id))
    chart_paddings = check.get("chartPaddings") or {}
    if "Legacy" not in chart_paddings or check.get("first") is None:
        raise BackendError("ImportChartCheck omitted Legacy padding or original first offset")
    first = float(check["first"])
    audio_padding = float(chart_paddings["Legacy"]) - first
    stage_song_dir = game_root / "Sinmai_Data" / "StreamingAssets" / "A900" / "music" / f"music{music_id:06d}"
    client.add_music(music_id, "A900")
    imported = client.import_chart(music_id, cleaned, "A900", 100, 22, 22001)
    if imported.get("fatal"):
        messages = [e.get("message", "") for e in imported.get("errors", []) if isinstance(e, dict)]
        raise BackendError("chart import failed: " + " | ".join(messages), messages=imported.get("errors", []))
    stage_audio = game_root / "Sinmai_Data" / "StreamingAssets" / "A900" / "SoundData"
    client.set_audio(music_id, "A900", data.track_name, data.track, audio_padding)
    staged_bg = None
    if data.bg is not None and data.bg_name is not None:
        client.set_jacket(music_id, "A900", data.bg_name, data.bg)
        staged_bg = work_dir / f"bg-{music_id:06d}{Path(data.bg_name).suffix.lower()}"
        staged_bg.write_bytes(data.bg)
    title, chart_count = _verify_song(stage_song_dir, music_id, cue_id)
    music_xml = (stage_song_dir / "Music.xml").read_text(encoding="utf-8-sig")
    return {"music_id": music_id, "cue_id": cue_id, "is_dx": is_dx, "first": first,
            "chart_padding_legacy": float(chart_paddings["Legacy"]), "audio_padding": audio_padding,
            "chart_count": chart_count, "title": title, "song_dir": str(stage_song_dir),
            "audio_dir": str(stage_audio), "bg_file": str(staged_bg) if staged_bg else None,
            "music_xml": music_xml, "check": check, "import": imported}


def _write_reports(report_dir: Path, run_id: str, rows: list[dict[str, Any]]) -> None:
    report_dir.mkdir(parents=True, exist_ok=True)
    json_path = report_dir / f"{run_id}.json"
    csv_path = report_dir / f"{run_id}.csv"
    atomic_write_text(json_path, json.dumps({"run_id": run_id, "rows": rows}, ensure_ascii=False, indent=2) + "\n")
    fields = ["archive", "content_hash", "status", "music_id", "cue_id", "is_dx", "chart_count",
              "empty_inotes_removed", "hold_h_normalizations", "first", "chart_padding_legacy",
              "audio_padding", "messages", "error"]
    with csv_path.open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, extrasaction="ignore")
        writer.writeheader()
        for row in rows:
            csv_row = dict(row)
            if "conversion_messages" in csv_row:
                csv_row["messages"] = json.dumps(csv_row.pop("conversion_messages"), ensure_ascii=False)
            writer.writerow(csv_row)


def run_import(package: Path, backend_url: str, limit: int | None) -> tuple[str, list[dict[str, Any]]]:
    package = package.resolve()
    if not package.is_absolute() or not (package / "Sinmai_Data" / "StreamingAssets").is_dir():
        raise RuntimeError("--package must be the absolute Package directory containing Sinmai_Data/StreamingAssets")
    if _has_running_game():
        raise RuntimeError("Sinmai.exe is running; close the game before import/deployment")
    majdata = package / "majdata"
    zips = sorted((p for p in majdata.glob("*.zip") if p.is_file()), key=lambda p: p.name.casefold())
    if limit is not None:
        zips = zips[:limit]
    if not zips:
        raise RuntimeError(f"no ZIP archives found in {majdata}")
    run_id = time.strftime("%Y%m%d-%H%M%S") + "-" + uuid.uuid4().hex[:6]
    work_dir = majdata / "_work" / run_id
    game_root = work_dir / "fake-game"
    work_dir.mkdir(parents=True, exist_ok=False)
    journal = ImportJournal(majdata / "import-state.json")
    reports = majdata / "import-reports"
    rows: list[dict[str, Any]] = []
    ready: list[dict[str, Any]] = []
    seen_content: dict[str, str] = {}
    used_ids = scan_used_ids(package)
    seed_stage(package, game_root)
    client = McmClient(backend_url)
    previous_game_path = client.get_game_path()
    client.set_game_path(game_root)
    try:
        for zip_path in zips:
            row: dict[str, Any] = {"archive": zip_path.name, "status": "failed", "empty_inotes_removed": []}
            try:
                data = read_archive(zip_path)
                row["content_hash"] = data.content_hash
                if data.content_hash in seen_content:
                    row.update({"status": "duplicate_content", "duplicate_of": seen_content[data.content_hash]})
                    rows.append(row)
                    continue
                seen_content[data.content_hash] = zip_path.name
                prior = journal.get(data.content_hash)
                if prior and prior.get("status") == "deployed":
                    bg_expected = prior.get("bg_expected", data.bg is not None)
                    intact = deployed_import_matches(package, int(prior.get("music_id", 0)),
                                                     int(prior.get("cue_id", 0)), bg_expected)
                    row.update({"status": "already_imported" if intact else "damaged_import",
                                "music_id": prior.get("music_id"), "cue_id": prior.get("cue_id")})
                    if not intact:
                        row["error"] = "journal says deployed, but live Music.xml/charts/audio/jackets/MusicSort is incomplete or missing"
                    rows.append(row)
                    continue
                if prior and prior.get("status") == "pending":
                    stage = prior.get("stage") or {}
                    song_dir = Path(stage.get("song_dir", ""))
                    audio_dir = Path(stage.get("audio_dir", ""))
                    if not song_dir.is_dir() or not audio_dir.is_dir():
                        raise DeploymentError("pending import stage is missing; refusing to allocate a replacement ID")
                    music_id, cue_id = int(stage["music_id"]), int(stage["cue_id"])
                    used_ids.update((music_id, cue_id))
                    row.update({"status": "pending_recovered", "music_id": music_id, "cue_id": cue_id,
                                "is_dx": stage.get("is_dx"), "chart_count": stage.get("chart_count"),
                                "first": stage.get("first"), "chart_padding_legacy": stage.get("chart_padding_legacy"),
                                "audio_padding": stage.get("audio_padding"), "title": stage.get("title")})
                    row["conversion_messages"] = stage.get("conversion_messages") or {
                        "validation": (stage.get("check") or {}).get("errors", []),
                        "import": (stage.get("import") or {}).get("errors", [])}
                    row["hold_h_normalizations"] = stage.get("hold_h_normalizations", 0)
                    ready.append({"row": row, "entry": stage})
                    rows.append(row)
                    _safe_print(f"staged recovery: {zip_path.name} -> {music_id}", flush=True)
                    continue
                cleaned, removed = clean_empty_inotes(data.maidata)
                row["empty_inotes_removed"] = removed
                if not has_nonempty_inote(cleaned):
                    raise ArchiveError("no nonempty inote sections remain after safe empty-section cleanup")
                check = client.check_chart(cleaned)
                original_errors = check.get("errors", [])
                row["conversion_messages"] = {"validation": original_errors}
                if check.get("accept") is not True:
                    normalized, inserted_h = normalize_missing_hold_h(cleaned)
                    if inserted_h:
                        normalized_check = client.check_chart(normalized)
                        if normalized_check.get("accept") is True:
                            cleaned = normalized
                            row["hold_h_normalizations"] = inserted_h
                            row["conversion_messages"]["normalization"] = [
                                f"Applied {inserted_h} omitted hold marker(s) in inote sections after original validation rejected; source ZIP preserved."
                            ]
                            row["conversion_messages"]["normalized_validation"] = normalized_check.get("errors", [])
                            check = normalized_check
                staged = _stage_validated_song(client, data, cleaned, check, game_root, work_dir, used_ids, package)
                row["conversion_messages"]["import"] = staged["import"].get("errors", [])
                row.update({"status": "verified", "music_id": staged["music_id"], "cue_id": staged["cue_id"],
                            "is_dx": staged["is_dx"], "chart_count": staged["chart_count"],
                            "first": staged["first"], "chart_padding_legacy": staged["chart_padding_legacy"],
                            "audio_padding": staged["audio_padding"], "title": staged["title"]})
                stage_entry = {**staged, "content_hash": data.content_hash, "archive": zip_path.name,
                               "bg_file": staged.get("bg_file"),
                               "conversion_messages": row.get("conversion_messages", {}),
                               "hold_h_normalizations": row.get("hold_h_normalizations", 0)}
                journal.record(data.content_hash, {"status": "pending", "music_id": staged["music_id"],
                                                   "cue_id": staged["cue_id"], "stage": stage_entry})
                ready.append({"row": row, "entry": stage_entry})
                _safe_print(f"staged: {zip_path.name} -> {staged['music_id']}", flush=True)
            except Exception as exc:
                row["error"] = str(exc)
                if isinstance(exc, BackendError) and exc.messages is not None:
                    row.setdefault("conversion_messages", {})["import"] = exc.messages
            rows.append(row)
            _write_reports(reports, run_id, rows)

        # Check the entire batch for path collisions before the first live mutation.
        collision_free: list[dict[str, Any]] = []
        recovered: list[dict[str, Any]] = []
        sort_path = package / "options" / "C001" / "music" / "MusicSort.xml"
        if not sort_path.is_file():
            raise DeploymentError(f"C001 MusicSort.xml is missing: {sort_path}")
        sort_ids = set(re.findall(r"<id>\s*(\d+)\s*</id>", sort_path.read_text(encoding="utf-8-sig")))
        batch_ids: set[str] = set()
        for item in ready:
            entry = item["entry"]
            try:
                pairs = _copy_targets(Path(entry["song_dir"]), Path(entry["audio_dir"]),
                                      Path(entry["bg_file"]) if entry.get("bg_file") else None,
                                      entry["music_id"], entry["cue_id"])
                targets = [package / "options" / "C001" / rel for _, rel in pairs]
                if deployment_matches(Path(entry["song_dir"]), Path(entry["audio_dir"]),
                                      Path(entry["bg_file"]) if entry.get("bg_file") else None,
                                      package, "C001", entry["music_id"], entry["cue_id"]):
                    recovered.append(item)
                    continue
                if str(entry["music_id"]) in sort_ids or str(entry["music_id"]) in batch_ids:
                    raise DeploymentError(f"MusicSort.xml ID collision: {entry['music_id']}")
                if any(target.exists() for target in targets):
                    raise DeploymentError("one or more target paths already exist")
                # Ensure multiple accepted songs cannot target the same output.
                for other in collision_free:
                    other_entry = other["entry"]
                    other_targets = {package / "options" / "C001" / rel for _, rel in _copy_targets(
                        Path(other_entry["song_dir"]), Path(other_entry["audio_dir"]),
                        Path(other_entry["bg_file"]) if other_entry.get("bg_file") else None,
                        other_entry["music_id"], other_entry["cue_id"])}
                    if set(targets) & other_targets:
                        raise DeploymentError("duplicate deployment paths within batch")
                collision_free.append(item)
                batch_ids.add(str(entry["music_id"]))
            except Exception as exc:
                item["row"]["status"] = "collision"
                item["row"]["error"] = str(exc)

        for item in recovered:
            row, entry = item["row"], item["entry"]
            row["status"] = "deployed_recovered"
            journal.record(entry["content_hash"], {"status": "deployed", "music_id": entry["music_id"],
                                                   "cue_id": entry["cue_id"], "title": entry["title"],
                                                   "bg_expected": bool(entry.get("bg_file")),
                                                   "conversion_messages": row.get("conversion_messages", {})})

        if _has_running_game():
            raise RuntimeError("Sinmai.exe started during staging; refusing deployment")
        for item in collision_free:
            row, entry = item["row"], item["entry"]
            try:
                song_dir = Path(entry["song_dir"])
                audio_dir = Path(entry["audio_dir"])
                bg_file = Path(entry["bg_file"]) if entry.get("bg_file") else None
                if deployment_matches(song_dir, audio_dir, bg_file, package, "C001", entry["music_id"], entry["cue_id"]):
                    row["status"] = "deployed_recovered"
                else:
                    deploy_song(song_dir, audio_dir, package, "C001", entry["music_id"], entry["cue_id"],
                                entry["music_xml"], bg_file)
                    row["status"] = "deployed"
                journal.record(entry["content_hash"], {"status": "deployed", "music_id": entry["music_id"],
                                                       "cue_id": entry["cue_id"], "title": entry["title"],
                                                       "bg_expected": bool(entry.get("bg_file")),
                                                       "conversion_messages": row.get("conversion_messages", {})})
            except Exception as exc:
                row["status"] = "failed_deploy"
                row["error"] = str(exc)
            if row.get("status", "").startswith("deployed"):
                _safe_print(f"deployed: {row['archive']} -> {entry['music_id']}", flush=True)
        _write_reports(reports, run_id, rows)
        return run_id, rows
    finally:
        if previous_game_path:
            try:
                client.set_game_path(Path(previous_game_path))
            except Exception as exc:
                _safe_print(f"warning: could not restore previous MCM game path: {exc}", file=sys.stderr)


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure:
            reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", required=True, type=Path, help="absolute game Package directory")
    parser.add_argument("--mcm-dir", type=Path,
                        default=Path(os.environ.get("MCM_DIR", r"C:\Users\Lost\AppData\Local\Temp\MaiChartManager_26.3.0.0")),
                        help="directory containing MaiChartManager.CLI.exe")
    parser.add_argument("--limit", type=int, help="maximum number of ZIP archives to process")
    parser.add_argument("--backend-url", help="existing local MCM backend base URL")
    args = parser.parse_args(argv)
    if args.limit is not None and args.limit <= 0:
        parser.error("--limit must be positive")
    if not args.package.is_absolute():
        parser.error("--package must be an absolute path")
    package = args.package.resolve()
    lock_path = package / "majdata" / ".import.lock"
    lock_path.parent.mkdir(parents=True, exist_ok=True)
    try:
        lock = lock_path.open("x", encoding="utf-8")
    except FileExistsError:
        _safe_print(f"another importer holds {lock_path}", file=sys.stderr)
        return 2
    try:
        lock.write(f"pid={os.getpid()}\n")
        if args.backend_url:
            run_id, rows = run_import(package, args.backend_url, args.limit)
        else:
            cli = args.mcm_dir / "MaiChartManager.CLI.exe"
            if not cli.is_file():
                raise RuntimeError(f"MaiChartManager CLI not found: {cli}")
            with OwnedBackend(cli) as url:
                run_id, rows = run_import(package, url, args.limit)
        deployed = sum(row.get("status", "").startswith("deployed") for row in rows)
        failed = sum(row.get("status") in {"failed", "failed_deploy", "collision", "damaged_import"} for row in rows)
        _safe_print(f"run={run_id} archives={len(rows)} deployed={deployed} failed={failed}")
        _safe_print(f"reports: {package / 'majdata' / 'import-reports' / (run_id + '.json')} and .csv")
        return 1 if failed else 0
    except Exception as exc:
        _safe_print(f"import failed: {exc}", file=sys.stderr)
        return 2
    finally:
        lock.close()
        lock_path.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(main())
