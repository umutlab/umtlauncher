using System;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;

// Exercises the release binary in an isolated directory without starting the game.
class Verify : IProgress<long>
{
    long received;
    public void Report(long bytes) { received = bytes; }

    static void Main()
    {
        var type = Assembly.LoadFrom("build/release/UMTLAUNCHER-Portable.exe").GetType("Launcher", true);
        const BindingFlags flags = BindingFlags.Static | BindingFlags.NonPublic;
        string directory = Path.GetFullPath("build/verify portable-" + Guid.NewGuid().ToString("N"));
        string root = (string)type.GetMethod("PortableRoot", flags).Invoke(null, new object[] {directory});
        if (root != Path.Combine(directory, "UMTLAUNCHER-Data")) throw new Exception("Unexpected data path");
        try
        {
            type.GetMethod("Extract", flags).Invoke(null, new object[] { new MemoryStream(new byte[64]), root });
            throw new Exception("Invalid payload was accepted");
        }
        catch (TargetInvocationException e)
        {
            if (!(e.InnerException is InvalidDataException) || Directory.Exists(root)) throw;
        }
        CheckReplace(type.GetMethod("Replace", flags), type.GetMethod("Recover", flags), directory);
        var progress = new Verify();
        var task = (Task)type.GetMethod("Prepare", flags).Invoke(null,
            new object[] {root, progress, CancellationToken.None});
        task.GetAwaiter().GetResult();
        type.GetMethod("CheckFiles", flags).Invoke(null, new object[] {root});
        if (!(bool)type.GetMethod("IsCurrent", flags).Invoke(null, new object[] {root})) throw new Exception("Version marker is missing");
        Console.WriteLine("Verified {0} bytes at {1}", progress.received, root);
    }

    static void Write(string path, string text)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        File.WriteAllText(path, text);
    }

    static void Expect(string path, string text)
    {
        if (!File.Exists(path) || File.ReadAllText(path) != text) throw new Exception("Unexpected content: " + path);
    }

    static void CheckReplace(MethodInfo replace, MethodInfo recover, string directory)
    {
        string old = Path.Combine(directory, "update/root"), payload = Path.Combine(directory, "update/payload");
        foreach (string file in new[] { "UMTLAUNCHER.exe", "launcher/launcher.jar", "launcher/stale.jar", "jre/x64/release",
                                       "jre/java-runtime-epsilon/release", "game/saves/world", "tl.properties" })
            Write(Path.Combine(old, file), "old");
        foreach (string file in new[] { "UMTLAUNCHER.exe", "launcher/launcher.jar", "jre/x64/release", "tl.properties", "tl.args" })
            Write(Path.Combine(payload, file), "new");

        // A locked file must leave the installed version untouched.
        using (new FileStream(Path.Combine(old, "launcher/launcher.jar"), FileMode.Open, FileAccess.Read, FileShare.None))
        {
            try
            {
                replace.Invoke(null, new object[] {payload, old});
                throw new Exception("Locked file was replaced");
            }
            catch (TargetInvocationException e)
            {
                if (!(e.InnerException is IOException) && !(e.InnerException is UnauthorizedAccessException)) throw;
            }
        }
        Expect(Path.Combine(old, "UMTLAUNCHER.exe"), "old");
        Expect(Path.Combine(old, "launcher/launcher.jar"), "old");
        Expect(Path.Combine(old, "jre/x64/release"), "old");
        if (Directory.Exists(old + ".old")) throw new Exception("Failed update was not rolled back");

        // Power loss: one entry already replaced, another one only moved away.
        Write(Path.Combine(old + ".old", "UMTLAUNCHER.exe"), "old");
        Write(Path.Combine(old, "UMTLAUNCHER.exe"), "new");
        Directory.CreateDirectory(Path.Combine(old + ".old", "jre"));
        Directory.Move(Path.Combine(old, "jre/x64"), Path.Combine(old + ".old", "jre/x64"));
        recover.Invoke(null, new object[] {old});
        Expect(Path.Combine(old, "UMTLAUNCHER.exe"), "old");
        Expect(Path.Combine(old, "jre/x64/release"), "old");
        Expect(Path.Combine(old, "game/saves/world"), "old");
        if (Directory.Exists(old + ".old")) throw new Exception("Interrupted update was not recovered");

        replace.Invoke(null, new object[] {payload, old});
        foreach (string file in new[] { "UMTLAUNCHER.exe", "launcher/launcher.jar", "jre/x64/release", "tl.args" })
            Expect(Path.Combine(old, file), "new");
        foreach (string file in new[] { "jre/java-runtime-epsilon/release", "game/saves/world", "tl.properties" })
            Expect(Path.Combine(old, file), "old");
        if (File.Exists(Path.Combine(old, "launcher/stale.jar"))) throw new Exception("Stale library was kept");
        Console.WriteLine("Update and rollback verified");
    }
}
