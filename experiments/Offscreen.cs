using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;

public static class Offscreen
{
    static readonly Color Partial = Color.FromArgb(128, 224, 48, 16);
    static readonly Color Opaque = Color.FromArgb(255, 36, 92, 231);

    static void Check(bool condition, string message)
    {
        if (!condition) throw new InvalidOperationException(message);
    }

    static void DrawLines(Graphics g, Font font, RectangleF bounds, string[] expected, string exactText)
    {
        var wrapped = new System.Collections.Generic.List<string>();
        string line = "";
        foreach (string word in exactText.Split(' '))
        {
            string next = line.Length == 0 ? word : line + " " + word;
            if (line.Length != 0 && g.MeasureString(next, font).Width > bounds.Width)
            {
                wrapped.Add(line);
                line = word;
            }
            else line = next;
        }
        wrapped.Add(line);
        Check(string.Join("|", expected) == string.Join("|", wrapped), "Line order or wrap changed: " + string.Join("|", wrapped));
        float y = bounds.Top;
        foreach (string text in wrapped)
        {
            SizeF size = g.MeasureString(text, font);
            Check(size.Width <= bounds.Width && y + size.Height <= bounds.Bottom, "Text overflow: " + text + " " + size + " in " + bounds);
            g.DrawString(text, font, Brushes.White, bounds.Left, y);
            y += font.GetHeight(g);
        }
    }

    static void Scene(Graphics g, Image image)
    {
        g.Clear(Color.Transparent);
        g.FillRectangle(Brushes.White, 64, 16, 128, 64);
        using (var brush = new SolidBrush(Partial)) g.FillRectangle(brush, 128, 16, 128, 64);
        using (var brush = new SolidBrush(Opaque)) g.FillRectangle(brush, 16, 16, 48, 64);
        using (var brush = new SolidBrush(Partial)) g.FillEllipse(brush, 282, 16, 64, 64);
        g.DrawImage(image, new Rectangle(888, 156, 360, 202));
        using (var lyric = new Font("Segoe UI", 31, FontStyle.Regular, GraphicsUnit.Pixel))
        using (var verse = new Font("Segoe UI", 27, FontStyle.Regular, GraphicsUnit.Pixel))
        using (var reference = new Font("Segoe UI", 20, FontStyle.Regular, GraphicsUnit.Pixel))
        {
            string[] lyrics = {
                "Here in the quiet, we bring you our praise",
                "Guide us in mercy through all of our days",
                "Give us the courage to listen and pray",
                "Help us to serve in the work of today"
            };
            for (int i = 0; i < lyrics.Length; i++)
                DrawLines(g, lyric, new RectangleF(52, 155 + 42 * i, 720, 56), new string[] { lyrics[i] }, lyrics[i]);
            string[] lines = {
                "For God so loved the world, that he gave his",
                "one and only Son, that whoever believes in",
                "him should not perish, but have eternal life."
            };
            float wrapWidth = 0;
            foreach (string line in lines) wrapWidth = Math.Max(wrapWidth, g.MeasureString(line, verse).Width);
            DrawLines(g, verse, new RectangleF(52, 400, wrapWidth + 1, 128), lines, string.Join(" ", lines));
            DrawLines(g, reference, new RectangleF(52, 535, 600, 60), new string[] { "John 3:16 · WEB" }, "John 3:16 · WEB");
        }
    }

    static byte Blend(byte foreground, byte alpha, byte background)
    {
        return (byte)((foreground * alpha + background * (255 - alpha) + 127) / 255);
    }

    static void Verify(Bitmap frame, string directory)
    {
        float scale = frame.Width / 1280f;
        Func<int, int, Color> at = (x, y) => frame.GetPixel((int)(x * scale), (int)(y * scale));
        Check(at(3, 3).A == 0 && at(21, 20).ToArgb() == Opaque.ToArgb(), "Alpha endpoints or RGB channels");
        Color raw = at(217, 20);
        Check(raw.A == 128 && Math.Abs(raw.R - 224) <= 2 && Math.Abs(raw.G - 48) <= 2 && Math.Abs(raw.B - 16) <= 2, "Partial alpha must contain straight RGB");
        Color overlap = at(145, 20);
        Check(overlap.A == 255 && Math.Abs(overlap.G - Blend(48, 128, 255)) <= 2, "Source-over blend");
        bool edge = false;
        for (int y = 16; y < 80; y++)
            for (int x = 282; x < 346; x++)
                if (at(x, y).A > 0 && at(x, y).A < 128) edge = true;
        Check(edge, "Missing partial edge coverage");

        foreach (byte bg in new byte[] { 24, 241 })
        {
            using (var composite = new Bitmap(frame.Width, frame.Height, PixelFormat.Format32bppArgb))
            {
                using (var g = Graphics.FromImage(composite))
                {
                    g.Clear(Color.FromArgb(bg, bg, bg));
                    g.DrawImageUnscaled(frame, 0, 0);
                }
                var sample = composite.GetPixel((int)(217 * scale), (int)(20 * scale));
                Check(sample.A == 255 && Math.Abs(sample.R - Blend(raw.R, raw.A, bg)) <= 2, "Reference composite");
                composite.Save(Path.Combine(directory, frame.Width + (bg == 24 ? "-dark.png" : "-light.png")));
            }
        }
        frame.Save(Path.Combine(directory, frame.Width + "-alpha.png"));
    }

    static void Percentiles(string label, double[] values)
    {
        Array.Sort(values);
        Console.Write(" {0} p50={1:F2}ms p95={2:F2}ms", label, values[(values.Length - 1) / 2], values[(int)Math.Ceiling(values.Length * .95) - 1]);
    }

    public static void Run(int width, int height, int seconds, string fixture, string directory)
    {
        int count = checked(seconds * 30);
        var generation = new double[count];
        var transfer = new double[count];
        var total = new double[count];
        var stalls = new double[count];
        int late = 0;
        int dropped = 0;
        int consecutive = 0;
        int longest = 0;
        long peak = 0;
        using (var source = new Bitmap(fixture))
        using (var frame = new Bitmap(width, height, PixelFormat.Format32bppArgb))
        using (var counter = new Font("Consolas", 24, FontStyle.Regular, GraphicsUnit.Pixel))
        {
            var bgra = new byte[checked(width * height * 4)];
            var rgba = new byte[bgra.Length];
            var process = Process.GetCurrentProcess();
            var cpuBefore = process.TotalProcessorTime;
            var timer = Stopwatch.StartNew();
            for (int i = 0; i < count; i++)
            {
                double period = 1000.0 / 30;
                double due = i * period;
                double remaining;
                while ((remaining = due - timer.Elapsed.TotalMilliseconds) > 1.5)
                    Thread.Sleep(Math.Max(1, (int)(remaining - 1)));
                while (timer.Elapsed.TotalMilliseconds < due) Thread.SpinWait(24);
                double start = timer.Elapsed.TotalMilliseconds;
                stalls[i] = start - due;
                if (stalls[i] >= period)
                {
                    dropped++;
                    longest = Math.Max(longest, ++consecutive);
                    continue;
                }
                using (var g = Graphics.FromImage(frame))
                {
                    g.ScaleTransform(width / 1280f, height / 720f);
                    g.SmoothingMode = SmoothingMode.AntiAlias;
                    g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
                    Scene(g, source);
                    g.DrawString("Frame " + i.ToString("0000") + " / " + due.ToString("F1") + " ms", counter, Brushes.White, 888, 372);
                }
                double rendered = timer.Elapsed.TotalMilliseconds;
                var data = frame.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
                try
                {
                    Check(data.Stride == width * 4, "Unexpected packed row stride");
                    Marshal.Copy(data.Scan0, bgra, 0, bgra.Length);
                }
                finally { frame.UnlockBits(data); }
                for (int p = 0; p < bgra.Length; p += 4)
                {
                    rgba[p] = bgra[p + 2];
                    rgba[p + 1] = bgra[p + 1];
                    rgba[p + 2] = bgra[p];
                    rgba[p + 3] = bgra[p + 3];
                }
                double end = timer.Elapsed.TotalMilliseconds;
                generation[i] = rendered - start;
                transfer[i] = end - rendered;
                total[i] = end - start;
                if (end > due + period)
                {
                    late++;
                    longest = Math.Max(longest, ++consecutive);
                }
                else consecutive = 0;
                if (i % 30 == 0)
                {
                    process.Refresh();
                    peak = Math.Max(peak, process.WorkingSet64);
                }
                int pixel = ((int)(20 * (height / 720f)) * width + (int)(21 * (width / 1280f))) * 4;
                Check(rgba[pixel] == Opaque.R && bgra[pixel] == Opaque.B && rgba[pixel + 3] == 255, "RGBA/BGRA mapping");
            }
            double elapsed = timer.Elapsed.TotalSeconds;
            double cpu = (process.TotalProcessorTime - cpuBefore).TotalSeconds;
            Verify(frame, directory);
            Console.Write("{0}x{1} stride={2} scheduled={3} late={4} dropped={5} longestMissStreak={6} elapsed={7:F2}s peakWorkingSet={8:F1}MiB cpu={9:F1}% of one logical core",
                width, height, width * 4, count, late, dropped, longest, elapsed, peak / 1048576.0, 100 * cpu / elapsed);
            if (dropped != 0)
            {
                generation = Array.FindAll(generation, value => value > 0);
                transfer = Array.FindAll(transfer, value => value > 0);
                total = Array.FindAll(total, value => value > 0);
            }
            Percentiles("generation", generation);
            Percentiles("transfer", transfer);
            Percentiles("total", total);
            Percentiles("wake", stalls);
            Console.WriteLine(" buffers=3 (surface+BGRA+RGBA) alpha/wrap=pass");
        }
    }
}
