using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Net.Http;
using System.Security.Cryptography;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static class Launcher
{
    const string BaseUrl = "https://raw.githubusercontent.com/umutlab/umtlauncher/727fc4cae186cd281b5a3ec50a82a3a6f2a8d534/windows.";
    const string Digest = "2C6FCF7DB56F920EEBD0E04BC9CE6B74303C6A108FED70B6DABE4DFD9EEEE805";
    const long Size = 166859872;
    const int Chunk = 40 * 1024 * 1024;
    const string Name = "UMTLAUNCHER.exe";
    const string PayloadVersion = "1.170.2.3";
    const string Marker = "payload.version";

    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        string root = PortableRoot(AppDomain.CurrentDomain.BaseDirectory);
        using (var guard = new Mutex(false, @"Local\umtlauncher-portable"))
        {
            try
            {
                if (!guard.WaitOne(0)) return;
            }
            catch (AbandonedMutexException) { } // Previous setup was interrupted.
            try
            {
                Recover(root);
                if (!IsCurrent(root))
                {
                    CheckNotRunning(root);
                    // A failed or cancelled update must not prevent the installed version from starting.
                    if (!Install(root) && !Directory.Exists(root)) return;
                    if (!IsCurrent(root) && Directory.Exists(BackupPath(root)))
                        throw new IOException("Güncelleme yarım kaldı. Bilgisayarı yeniden başlatıp EXE'yi tekrar açın; önceki sürüm geri yüklenecek.");
                }
                CheckFiles(root);
                Process.Start(new ProcessStartInfo(Path.Combine(root, Name)) {
                    UseShellExecute = false, WorkingDirectory = root
                });
            }
            catch (Exception ex)
            {
                MessageBox.Show(ex.Message, "UMTLAUNCHER", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
            finally { guard.ReleaseMutex(); }
        }
    }

    internal static string PortableRoot(string directory)
    {
        return Path.Combine(directory, "UMTLAUNCHER-Data");
    }

    internal static bool IsCurrent(string root)
    {
        string marker = Path.Combine(root, Marker);
        Version installed;
        // Never downgrade: an older EXE may be started next to newer files.
        return File.Exists(marker) && Version.TryParse(File.ReadAllText(marker).Trim(), out installed) &&
            installed >= new Version(PayloadVersion);
    }

    internal static string BackupPath(string root) { return root + ".old"; }

    static bool Install(string root)
    {
        bool update = Directory.Exists(root);
        using (var cancel = new CancellationTokenSource())
        using (var form = new Form {
            Text = "UMTLAUNCHER Portable", ClientSize = new Size(440, 146),
            FormBorderStyle = FormBorderStyle.FixedDialog, StartPosition = FormStartPosition.CenterScreen,
            BackColor = Color.FromArgb(16, 28, 41), ForeColor = Color.White, MaximizeBox = false,
            Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath),
            Font = new Font("Segoe UI", 10)
        })
        {
            var status = new Label { Left = 22, Top = 18, Width = 400, Height = 28,
                                     Text = update ? "Güncelleme hazırlanıyor…" : "Taşınabilir sürüm hazırlanıyor…" };
            var bar = new ProgressBar { Left = 24, Top = 54, Width = 392, Height = 12 };
            var stop = new Button { Left = 316, Top = 87, Width = 100, Height = 36,
                                    Text = "İptal", FlatStyle = FlatStyle.Flat };
            form.Controls.AddRange(new Control[] { status, bar, stop });
            bool done = false, installed = false;
            stop.Click += (s, e) => form.Close();
            form.FormClosing += (s, e) => {
                if (done) return;
                e.Cancel = true;
                stop.Enabled = false;
                status.Text = "İptal ediliyor…";
                cancel.Cancel();
            };
            form.Shown += async (s, e) => {
                var progress = new Progress<long>(bytes => {
                    if (done || cancel.IsCancellationRequested) return;
                    bar.Value = (int)(bytes * 100 / Size);
                    status.Text = bytes == Size ? "Dosyalar doğrulanıyor ve açılıyor…" :
                        String.Format("İndiriliyor   {0:0.0} / {1:0.0} MiB", bytes / 1048576d, Size / 1048576d);
                });
                try
                {
                    await Task.Run(() => Prepare(root, progress, cancel.Token));
                    installed = true;
                }
                catch (Exception ex)
                {
                    if (!cancel.IsCancellationRequested)
                        MessageBox.Show(form, (update ? "Güncelleme yapılamadı, kurulu sürüm açılacak." :
                            "Dosyalar hazırlanamadı. EXE'yi yazılabilir bir klasöre taşıyıp tekrar deneyin.") + "\n\n" + ex.Message,
                                        "UMTLAUNCHER", MessageBoxButtons.OK, MessageBoxIcon.Error);
                }
                finally { done = true; form.Close(); }
            };
            form.ShowDialog();
            return installed && !cancel.IsCancellationRequested;
        }
    }

    internal static async Task Prepare(string root, IProgress<long> progress, CancellationToken token)
    {
        System.Net.ServicePointManager.SecurityProtocol = System.Net.SecurityProtocolType.Tls12;
        bool update = Directory.Exists(root);

        // Keep staging paths shorter than the final path for legacy Windows ZIP APIs.
        string stage = Path.Combine(Path.GetDirectoryName(root), Path.GetRandomFileName());
        Directory.CreateDirectory(stage);
        try
        {
            string payload = Path.Combine(stage, "a");
            using (var zip = new FileStream(Path.Combine(stage, "windows.zip"), FileMode.CreateNew,
                                           FileAccess.ReadWrite, FileShare.None))
            using (var client = new HttpClient())
            using (var timeout = CancellationTokenSource.CreateLinkedTokenSource(token))
            {
                timeout.CancelAfter(TimeSpan.FromMinutes(20));
                var buffer = new byte[81920];
                for (int part = 0; zip.Length < Size; part++)
                {
                    long end = Math.Min(Size, zip.Length + Chunk);
                    using (var response = await client.GetAsync(BaseUrl + part, HttpCompletionOption.ResponseHeadersRead, timeout.Token))
                    {
                        response.EnsureSuccessStatusCode();
                        using (var stream = await response.Content.ReadAsStreamAsync())
                        {
                            int count;
                            while ((count = await stream.ReadAsync(buffer, 0, buffer.Length, timeout.Token)) > 0)
                            {
                                if (zip.Length + count > end) throw new InvalidDataException("Beklenmeyen dosya boyutu.");
                                zip.Write(buffer, 0, count);
                                progress.Report(zip.Length);
                            }
                        }
                    }
                    if (zip.Length != end) throw new InvalidDataException("İndirme eksik kaldı.");
                }
                token.ThrowIfCancellationRequested();
                Extract(zip, payload);
            }
            // Windows may still hold a newly extracted executable open briefly.
            for (int attempt = 0; ; attempt++)
            {
                token.ThrowIfCancellationRequested();
                try
                {
                    if (update)
                    {
                        CheckNotRunning(root);
                        Replace(payload, root);
                    }
                    else
                    {
                        Directory.Move(payload, root);
                        File.WriteAllText(Path.Combine(root, Marker), PayloadVersion);
                    }
                    break;
                }
                catch (IOException)
                {
                    if (attempt >= 10 || (!update && Directory.Exists(root)) || Directory.Exists(BackupPath(root))) throw;
                }
                catch (UnauthorizedAccessException)
                {
                    if (attempt >= 10 || Directory.Exists(BackupPath(root))) throw;
                }
                await Task.Delay(150 * (attempt + 1), token);
            }
        }
        finally
        {
            TryDelete(stage);
        }
    }

    static void TryDelete(string directory)
    {
        try { Directory.Delete(directory, true); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }

    static void CheckNotRunning(string root)
    {
        string jar = Path.Combine(root, "launcher/launcher.jar");
        if (!File.Exists(jar)) return;
        try { using (new FileStream(jar, FileMode.Open, FileAccess.Read, FileShare.None)) { } }
        catch (IOException) { throw new IOException("UMTLAUNCHER açık. Güncellemek için kapatıp yeniden deneyin."); }
    }

    // Replaces program files only: worlds, settings and downloaded Java runtimes stay where they are.
    // The backup folder exists only while files are being replaced, see Recover.
    internal static void Replace(string payload, string root)
    {
        string backup = BackupPath(root);
        Directory.CreateDirectory(Path.Combine(root, "jre"));
        File.Delete(Path.Combine(root, Marker));
        Directory.CreateDirectory(Path.Combine(backup, "jre"));
        try
        {
            foreach (string entry in Entries(payload))
            {
                string target = Path.Combine(root, entry);
                if (entry == "tl.properties" && File.Exists(target)) continue;
                if (Exists(target)) Directory.Move(target, Path.Combine(backup, entry));
                Directory.Move(Path.Combine(payload, entry), target);
            }
            File.WriteAllText(Path.Combine(root, Marker), PayloadVersion);
        }
        catch
        {
            Restore(root, payload);
            throw;
        }
        TryDelete(backup);
    }

    // Finishes an update that was interrupted by a crash or power loss.
    internal static void Recover(string root)
    {
        if (!Directory.Exists(BackupPath(root))) return;
        if (IsCurrent(root))
        {
            TryDelete(BackupPath(root));
            return;
        }
        string discard = Path.Combine(Path.GetDirectoryName(root), Path.GetRandomFileName());
        try { Restore(root, discard); }
        finally { TryDelete(discard); }
    }

    static void Restore(string root, string discard)
    {
        string backup = BackupPath(root);
        Directory.CreateDirectory(Path.Combine(discard, "jre"));
        foreach (string entry in Entries(backup))
        {
            string target = Path.Combine(root, entry);
            if (Exists(target)) Directory.Move(target, Path.Combine(discard, entry));
            Directory.Move(Path.Combine(backup, entry), target);
        }
        Directory.Delete(backup, true);
    }

    static List<string> Entries(string directory)
    {
        var entries = new List<string>();
        foreach (string path in Directory.GetFileSystemEntries(directory))
        {
            string name = Path.GetFileName(path);
            if (name != "game" && name != "jre") entries.Add(name);
        }
        string jre = Path.Combine(directory, "jre");
        if (Directory.Exists(jre))
            foreach (string path in Directory.GetFileSystemEntries(jre))
                entries.Add(Path.Combine("jre", Path.GetFileName(path)));
        return entries;
    }

    static bool Exists(string path) { return File.Exists(path) || Directory.Exists(path); }

    internal static void Extract(Stream zip, string payload)
    {
        zip.Position = 0;
        using (var sha = SHA256.Create())
            if (BitConverter.ToString(sha.ComputeHash(zip)).Replace("-", "") != Digest)
                throw new InvalidDataException("SHA-256 doğrulaması başarısız oldu.");
        zip.Position = 0;
        using (var archive = new ZipArchive(zip, ZipArchiveMode.Read, true))
            archive.ExtractToDirectory(payload);
        CheckFiles(payload);
    }

    internal static void CheckFiles(string root)
    {
        foreach (string file in new[] { Name, "tl.args", "stubLauncher.args", "launcher/bootstrap.jar",
                                       "launcher/launcher.jar", "jre/x64/bin/java.exe", "jre/arm64/bin/java.exe" })
            if (!File.Exists(Path.Combine(root, file)))
                throw new FileNotFoundException("Eksik dosya: " + Path.Combine(root, file) +
                    "\nOyun verilerinizi yedekleyin ve kurulum klasörünü yeniden adlandırıp tekrar deneyin.");
    }
}
