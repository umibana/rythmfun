using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

internal sealed class Entry
{
    public string Id, Source, Hash;
    public long Length;
    public long Ticks;
}

internal static class PrepareArtwork
{
    private const int DefaultCover = 512;
    private const int DefaultThumb = 128;
    private static string package, artwork, manifestPath;
    private static int coverSize = DefaultCover, thumbSize = DefaultThumb;
    private static int generated, reused, failed;
    private static readonly Regex NamePattern = new Regex("^ui_jacket_([0-9]{6})\\.(jpg|jpeg|png)$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

    private static string Arg(string[] args, string key, string fallback)
    {
        for (int i = 0; i + 1 < args.Length; i++) if (args[i] == key) return args[i + 1];
        return fallback;
    }

    private static Dictionary<string, Entry> ReadManifest()
    {
        var entries = new Dictionary<string, Entry>(StringComparer.Ordinal);
        if (!File.Exists(manifestPath)) return entries;
        try
        {
            var doc = new XmlDocument();
            doc.Load(manifestPath);
            XmlElement root = doc.DocumentElement;
            if (root == null || root.GetAttribute("version") != "1" || root.GetAttribute("cover") != coverSize.ToString(CultureInfo.InvariantCulture) || root.GetAttribute("thumb") != thumbSize.ToString(CultureInfo.InvariantCulture)) return entries;
            foreach (XmlNode node in root.SelectNodes("entry"))
            {
                var e = new Entry { Id = node.Attributes["id"].Value, Source = node.Attributes["source"].Value, Hash = node.Attributes["sha256"].Value,
                    Length = long.Parse(node.Attributes["length"].Value, CultureInfo.InvariantCulture), Ticks = long.Parse(node.Attributes["ticks"].Value, CultureInfo.InvariantCulture) };
                entries[e.Id] = e;
            }
        }
        catch { return new Dictionary<string, Entry>(StringComparer.Ordinal); }
        return entries;
    }

    private static void WriteManifest(Dictionary<string, Entry> entries)
    {
        string temp = manifestPath + ".tmp";
        var settings = new XmlWriterSettings { Encoding = new UTF8Encoding(false), Indent = true };
        using (var writer = XmlWriter.Create(temp, settings))
        {
            writer.WriteStartDocument(); writer.WriteStartElement("artworkCache");
            writer.WriteAttributeString("version", "1"); writer.WriteAttributeString("cover", coverSize.ToString(CultureInfo.InvariantCulture)); writer.WriteAttributeString("thumb", thumbSize.ToString(CultureInfo.InvariantCulture));
            foreach (Entry e in entries.Values.OrderBy(x => x.Id, StringComparer.Ordinal))
            {
                writer.WriteStartElement("entry"); writer.WriteAttributeString("id", e.Id); writer.WriteAttributeString("source", e.Source);
                writer.WriteAttributeString("length", e.Length.ToString(CultureInfo.InvariantCulture)); writer.WriteAttributeString("ticks", e.Ticks.ToString(CultureInfo.InvariantCulture)); writer.WriteAttributeString("sha256", e.Hash); writer.WriteEndElement();
            }
            writer.WriteEndElement(); writer.WriteEndDocument();
        }
        Replace(temp, manifestPath);
    }

    private static void Replace(string temp, string destination)
    {
        if (File.Exists(destination)) File.Replace(temp, destination, null);
        else File.Move(temp, destination);
    }

    private static string HashFile(string path)
    {
        using (var sha = SHA256.Create())
        using (var stream = File.OpenRead(path)) return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }

    private static void ValidateJpeg(string path, int size)
    {
        using (var image = Image.FromFile(path))
            if (image.Width != size || image.Height != size) throw new InvalidDataException("Invalid cached dimensions: " + path);
    }

    private static bool CachedPairValid(string cover, string thumb)
    {
        if (!File.Exists(cover) || !File.Exists(thumb)) return false;
        try { ValidateJpeg(cover, coverSize); ValidateJpeg(thumb, thumbSize); return true; }
        catch { return false; }
    }

    private static void DrawFit(string source, int size, string destination, long quality)
    {
        using (var original = Image.FromFile(source))
        {
            int orientation = 1;
            const int orientationId = 0x0112;
            if (original.PropertyIdList.Contains(orientationId))
            {
                try { orientation = BitConverter.ToUInt16(original.GetPropertyItem(orientationId).Value, 0); } catch { }
            }
            switch (orientation)
            {
                case 2: original.RotateFlip(RotateFlipType.RotateNoneFlipX); break;
                case 3: original.RotateFlip(RotateFlipType.Rotate180FlipNone); break;
                case 4: original.RotateFlip(RotateFlipType.Rotate180FlipX); break;
                case 5: original.RotateFlip(RotateFlipType.Rotate90FlipX); break;
                case 6: original.RotateFlip(RotateFlipType.Rotate90FlipNone); break;
                case 7: original.RotateFlip(RotateFlipType.Rotate270FlipX); break;
                case 8: original.RotateFlip(RotateFlipType.Rotate270FlipNone); break;
            }
            using (var bitmap = new Bitmap(size, size, PixelFormat.Format24bppRgb))
            using (var graphics = Graphics.FromImage(bitmap))
            {
                graphics.Clear(Color.White);
                graphics.CompositingQuality = CompositingQuality.HighQuality;
                graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
                graphics.SmoothingMode = SmoothingMode.HighQuality;
                graphics.PixelOffsetMode = PixelOffsetMode.HighQuality;
                double scale = Math.Min((double)size / original.Width, (double)size / original.Height);
                int width = Math.Max(1, (int)Math.Round(original.Width * scale));
                int height = Math.Max(1, (int)Math.Round(original.Height * scale));
                int x = (size - width) / 2, y = (size - height) / 2;
                graphics.DrawImage(original, new Rectangle(x, y, width, height));
                string temp = destination + ".tmp";
                ImageCodecInfo codec = ImageCodecInfo.GetImageEncoders().First(c => c.MimeType == "image/jpeg");
                using (var parameters = new EncoderParameters(1))
                {
                    parameters.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, quality);
                    bitmap.Save(temp, codec, parameters);
                }
                ValidateJpeg(temp, size);
                Replace(temp, destination);
            }
        }
    }

    private static IEnumerable<string> FindSources()
    {
        string path = Path.Combine(package, "options", "C001", "AssetBundleImages", "jacket");
        if (!Directory.Exists(path)) return Enumerable.Empty<string>();
        return Directory.GetFiles(path, "*", SearchOption.TopDirectoryOnly)
            .Where(f => NamePattern.IsMatch(Path.GetFileName(f)))
            .OrderBy(f => Path.GetFileName(f), StringComparer.OrdinalIgnoreCase);
    }

    public static int Main(string[] args)
    {
        try
        {
            string packageArg = Arg(args, "--package", null);
            if (String.IsNullOrWhiteSpace(packageArg)) { Console.Error.WriteLine("Usage: PrepareArtwork.exe --package <Package> [--cover-size 512] [--thumb-size 128]"); return 2; }
            package = Path.GetFullPath(packageArg);
            if (!Directory.Exists(package)) throw new DirectoryNotFoundException(package);
            if (!Int32.TryParse(Arg(args, "--cover-size", DefaultCover.ToString()), out coverSize) || coverSize < 1 || coverSize > 4096 ||
                !Int32.TryParse(Arg(args, "--thumb-size", DefaultThumb.ToString()), out thumbSize) || thumbSize < 1 || thumbSize > 4096) throw new ArgumentException("Image sizes must be between 1 and 4096.");
            artwork = Path.Combine(package, "majdata-cache", "artwork");
            Directory.CreateDirectory(artwork);
            using (new FileStream(Path.Combine(artwork, ".prepare.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None))
            {
                manifestPath = Path.Combine(artwork, "manifest.xml");
                Dictionary<string, Entry> entries = ReadManifest();
                var byId = new Dictionary<string, List<string>>(StringComparer.Ordinal);
                foreach (string source in FindSources())
                {
                    Match match = NamePattern.Match(Path.GetFileName(source));
                    string id = match.Groups[1].Value;
                    if (!byId.ContainsKey(id)) byId[id] = new List<string>();
                    byId[id].Add(source);
                }
                foreach (KeyValuePair<string, List<string>> pair in byId)
                {
                    string id = pair.Key;
                    string source = pair.Value[0];
                    string directory = Path.Combine(artwork, id);
                    string cover = Path.Combine(directory, "cover.jpg"), thumb = Path.Combine(directory, "thumb.jpg");
                    try
                    {
                        if (pair.Value.Count > 1) throw new InvalidDataException("Ambiguous jacket files for " + id);
                        Directory.CreateDirectory(directory);
                        FileInfo info = new FileInfo(source);
                        Entry previous;
                        bool cachedPairValid = CachedPairValid(cover, thumb);
                        if (entries.TryGetValue(id, out previous) && previous.Source == Path.GetFileName(source) && previous.Length == info.Length && previous.Ticks == info.LastWriteTimeUtc.Ticks && cachedPairValid)
                        {
                            reused++; continue;
                        }
                        string hash = HashFile(source);
                        if (entries.TryGetValue(id, out previous) && previous.Source == Path.GetFileName(source) && previous.Hash == hash && cachedPairValid)
                        {
                            previous.Length = info.Length; previous.Ticks = info.LastWriteTimeUtc.Ticks; entries[id] = previous; reused++; continue;
                        }
                        // Stage both derived files before replacing either existing cache file.
                        string stagedCover = cover + ".stage", stagedThumb = thumb + ".stage";
                        DrawFit(source, coverSize, stagedCover, 90);
                        DrawFit(source, thumbSize, stagedThumb, 85);
                        Replace(stagedCover, cover);
                        Replace(stagedThumb, thumb);
                        entries[id] = new Entry { Id = id, Source = Path.GetFileName(source), Length = info.Length, Ticks = info.LastWriteTimeUtc.Ticks, Hash = hash };
                        generated++;
                    }
                    catch (Exception e) { failed++; Console.Error.WriteLine("ERROR " + id + ": " + e.Message); }
                }
                // Do not keep intercepting an ID after its local source was removed.
                // Leave unreferenced derived files available for manual recovery.
                foreach (string id in entries.Keys.Where(id => !byId.ContainsKey(id)).ToArray()) entries.Remove(id);
                WriteManifest(entries);
            }
            Console.WriteLine("Artwork cache: generated={0} reused={1} failed={2}", generated, reused, failed);
            return failed == 0 ? 0 : 1;
        }
        catch (Exception e) { Console.Error.WriteLine("ERROR: " + e.Message); return 2; }
    }
}
