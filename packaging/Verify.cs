// Build-only smoke test. Exercise the packaged assembly without requiring UAC
// or accessing the actual ProgramData cache.
using System;
using System.IO;
using System.Reflection;
using System.Security.Principal;
using System.Linq;
using System.Threading.Tasks;

internal static class Verify
{
    private static void Main(string[] args)
    {
        var app = Assembly.LoadFile(Path.GetFullPath(args[0]));
        var root = Path.Combine(Path.GetDirectoryName(app.Location), "single-file", "test-" + Guid.NewGuid().ToString("N"));
        var method = app.GetType("Launcher").GetMethod("Prepare", BindingFlags.Static | BindingFlags.NonPublic);
        var owner = WindowsIdentity.GetCurrent().User;
        Func<string> prepare = () => (string)method.Invoke(null, new object[] { root, owner });
        try
        {
            var tasks = new[] { Task.Run(prepare), Task.Run(prepare) };
            Task.WaitAll(tasks);
            string dir = tasks[0].Result;
            if (tasks[1].Result != dir) throw new Exception("Conflicting cache paths");
            var files = Directory.GetFiles(dir, "*", SearchOption.AllDirectories);
            var stamps = files.Select(File.GetLastWriteTimeUtc).ToArray();
            if (dir != prepare() || !files.Select(File.GetLastWriteTimeUtc).SequenceEqual(stamps))
                throw new Exception("Cache not reused");
            var appFile = Path.Combine(dir, "LinkEcho.exe");
            var pri = Path.Combine(dir, "resources.pri");
            File.Delete(appFile);
            File.WriteAllText(pri, "broken");
            prepare();
            if (!File.Exists(appFile) || File.ReadAllText(Path.Combine(dir, "LICENSE")).Length == 0 ||
                new FileInfo(pri).Length <= 6) throw new Exception("Cache not repaired");

            var locales = files.Where(f => f.EndsWith(".mui")).Select(f => new FileInfo(f).Directory.Name).Distinct().OrderBy(s => s).ToArray();
            if (!locales.SequenceEqual(new[] { "en-US", "zh-CN" })) throw new Exception("Unexpected locales");

            File.WriteAllText(Path.Combine(dir, "extra.dll"), "");
            try { prepare(); throw new Exception("Unexpected cache file accepted"); }
            catch (TargetInvocationException ex) { if (!(ex.InnerException is InvalidDataException)) throw; }
            Console.WriteLine("Passed: parallel extraction, reuse, repair, language filtering, unexpected file rejection ({0} files)", files.Length);
        }
        finally
        {
            if (Directory.Exists(root)) Directory.Delete(root, true);
        }
    }
}
