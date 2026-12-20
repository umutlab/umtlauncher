using System;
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
    const string BaseUrl = "https://raw.githubusercontent.com/umutlab/umtlauncher/bcb257da5bc4c39e4d60e11fc26d7bd157587f84/windows.";
    const string Digest = "008EAEB28338AE56CDF0DCB666E1F4234AB3B16C16680E48FECAF189B64B67B0";
    const long Size = 161023298;
    const int Chunk = 40 * 1024 * 1024;
    const string Name = "UMTLAUNCHER.exe";

    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        string root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                                   "umtlauncher", "1.170.2");
        using (var guard = new Mutex(false, @"Local\umtlauncher-1.170.2"))
        {
            try
            {
                if (!guard.WaitOne(0)) return;
            }
            catch (AbandonedMutexException) { } // Previous setup was interrupted.
            try
            {
                if (!Directory.Exists(root) && !Install(root)) return;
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

    static bool Install(string root)
    {
        using (var cancel = new CancellationTokenSource())
        using (var form = new Form {
            Text = "UMTLAUNCHER", ClientSize = new Size(440, 146),
            FormBorderStyle = FormBorderStyle.FixedDialog, StartPosition = FormStartPosition.CenterScreen,
            BackColor = Color.FromArgb(16, 28, 41), ForeColor = Color.White, MaximizeBox = false,
            Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath),
            Font = new Font("Segoe UI", 10)
        })
        {
            var status = new Label { Left = 22, Top = 18, Width = 400, Height = 28,
                                     Text = "İlk kurulum hazırlanıyor…" };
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
                        MessageBox.Show(form, "Kurulum tamamlanamadı. Lütfen tekrar deneyin.\n\n" + ex.Message,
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
        string stage = root + ".tmp-" + Guid.NewGuid().ToString("N");
        Directory.CreateDirectory(stage);
        try
        {
            string payload = Path.Combine(stage, "app");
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
            token.ThrowIfCancellationRequested();
            Directory.Move(payload, root);
        }
        finally
        {
            try { Directory.Delete(stage, true); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }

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
