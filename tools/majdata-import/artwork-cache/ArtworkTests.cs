using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;

internal static class ArtworkTests
{
    private static int assertions;
    private static string root;
    private static string exe;

    private static void Assert(bool ok, string message)
    {
        assertions++;
        if (!ok) throw new Exception("FAIL: " + message);
    }

    private static int Run(string package, int cover, int thumb)
    {
        var start = new ProcessStartInfo(exe, "--package \"" + package + "\" --cover-size " + cover + " --thumb-size " + thumb);
        start.UseShellExecute = false;
        start.RedirectStandardOutput = true;
        start.RedirectStandardError = true;
        using (var process = Process.Start(start))
        {
            string output = process.StandardOutput.ReadToEnd();
            string error = process.StandardError.ReadToEnd();
            process.WaitForExit();
            if (process.ExitCode != 0) Console.WriteLine(output + error);
            return process.ExitCode;
        }
    }

    private static void SaveFixture(string path, Color color, int width, int height)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        using (var bitmap = new Bitmap(width, height))
        using (var graphics = Graphics.FromImage(bitmap))
        {
            graphics.Clear(color);
            bitmap.Save(path, System.Drawing.Imaging.ImageFormat.Jpeg);
        }
    }

    private static string Output(string package, string id, string name)
    {
        return Path.Combine(package, "majdata-cache", "artwork", id, name);
    }

    public static int Main(string[] args)
    {
        exe = Path.GetFullPath(args[0]);
        root = Path.Combine(Path.GetTempPath(), "artwork test [日本語] " + Guid.NewGuid().ToString("N"));
        string package = Path.Combine(root, "package with spaces [日本語]");
        string source = Path.Combine(package, "options", "C001", "AssetBundleImages", "jacket", "ui_jacket_000001.jpg");
        try
        {
            SaveFixture(source, Color.Crimson, 900, 300);
            Assert(Run(package, 512, 128) == 0, "cold run succeeds on unicode path");
            string cover = Output(package, "000001", "cover.jpg");
            string thumb = Output(package, "000001", "thumb.jpg");
            using (var image = Image.FromFile(cover)) Assert(image.Width == 512 && image.Height == 512, "cover dimensions");
            using (var image = Image.FromFile(thumb)) Assert(image.Width == 128 && image.Height == 128, "thumbnail dimensions");
            DateTime coverTime = File.GetLastWriteTimeUtc(cover);
            DateTime thumbTime = File.GetLastWriteTimeUtc(thumb);
            Assert(Run(package, 512, 128) == 0, "warm run succeeds");
            Assert(File.GetLastWriteTimeUtc(cover) == coverTime && File.GetLastWriteTimeUtc(thumb) == thumbTime, "warm run does not rewrite outputs");

            File.SetLastWriteTimeUtc(source, DateTime.UtcNow.AddMinutes(-1));
            Assert(Run(package, 512, 128) == 0, "timestamp-only run succeeds");
            Assert(File.GetLastWriteTimeUtc(cover) == coverTime, "timestamp-only change avoids regeneration");

            using (var wrongSize = new Bitmap(23, 23)) wrongSize.Save(thumb, System.Drawing.Imaging.ImageFormat.Jpeg);
            Assert(Run(package, 512, 128) == 0, "wrong-sized cached output is repaired");
            using (var image = Image.FromFile(thumb)) Assert(image.Width == 128 && image.Height == 128, "repaired thumbnail dimensions");

            SaveFixture(source, Color.DarkBlue, 4000, 800);
            Assert(Run(package, 512, 128) == 0, "changed source regenerates");
            DateTime changedTime = File.GetLastWriteTimeUtc(cover);
            File.Delete(thumb);
            Assert(Run(package, 512, 128) == 0 && File.Exists(thumb), "missing thumbnail repairs pair");
            Assert(File.GetLastWriteTimeUtc(cover) >= changedTime, "missing output repair completes");

            byte[] goodCover = File.ReadAllBytes(cover);
            File.WriteAllText(source, "not an image");
            Assert(Run(package, 512, 128) != 0, "bad image is reported");
            Assert(File.ReadAllBytes(cover).Length == goodCover.Length, "bad image preserves previous output");
            File.Move(source, Path.Combine(root, "removed-source.jpg"));
            Assert(Run(package, 512, 128) == 0, "removed source run succeeds");
            string manifest = Path.Combine(package, "majdata-cache", "artwork", "manifest.xml");
            Assert(!File.ReadAllText(manifest).Contains("id=\"000001\""), "removed source stops intercepting native artwork");
            Console.WriteLine("PASS " + assertions + " assertions");
            return 0;
        }
        catch (Exception e)
        {
            Console.Error.WriteLine(e.ToString());
            return 1;
        }
        finally
        {
            try { Directory.Delete(root, true); } catch { }
        }
    }
}
