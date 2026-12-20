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
        var progress = new Verify();
        var task = (Task)type.GetMethod("Prepare", flags).Invoke(null,
            new object[] {root, progress, CancellationToken.None});
        task.GetAwaiter().GetResult();
        type.GetMethod("CheckFiles", flags).Invoke(null, new object[] {root});
        Console.WriteLine("Verified {0} bytes at {1}", progress.received, root);
    }
}
