using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.AccessControl;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("LinkEcho")]
[assembly: AssemblyProduct("LinkEcho")]
[assembly: AssemblyDescription("LinkEcho Portable")]
[assembly: AssemblyVersion("2.0.0.0")]

internal static class Launcher
{
    private static readonly Assembly Bundle = typeof(Launcher).Assembly;

    private static string Digest(Stream stream)
    {
        using (var sha = SHA256.Create())
            return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "");
    }

    // The child runs elevated. Never use a user-writable temp or download
    // directory for the program and the DLLs it loads.
    private static void SecureRoot(string root, SecurityIdentifier owner)
    {
        var system = new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null);
        var acl = new DirectorySecurity();
        acl.SetOwner(owner);
        acl.SetAccessRuleProtection(true, false);
        foreach (var sid in new[] { owner, system })
            acl.AddAccessRule(new FileSystemAccessRule(sid, FileSystemRights.FullControl,
                InheritanceFlags.ContainerInherit | InheritanceFlags.ObjectInherit,
                PropagationFlags.None, AccessControlType.Allow));

        var dir = Directory.CreateDirectory(root, acl);
        var actual = dir.GetAccessControl();
        if ((dir.Attributes & FileAttributes.ReparsePoint) != 0 ||
            !owner.Equals(actual.GetOwner(typeof(SecurityIdentifier))) ||
            !actual.AreAccessRulesProtected)
            throw new UnauthorizedAccessException(root);

        foreach (FileSystemAccessRule rule in actual.GetAccessRules(true, true, typeof(SecurityIdentifier)))
            if (!owner.Equals(rule.IdentityReference) && !system.Equals(rule.IdentityReference))
                throw new UnauthorizedAccessException(root);
    }

    private static FileStream Lock(string path)
    {
        for (int attempt = 0; ; attempt++)
        {
            try { return File.Open(path, FileMode.OpenOrCreate, FileAccess.Write, FileShare.None); }
            catch (IOException ex)
            {
                if ((ex.HResult & 0xffff) != 32 || attempt >= 200) throw;
                Thread.Sleep(50);
            }
        }
    }

    private static void CheckTree(string dir, HashSet<string> allowed)
    {
        foreach (var item in new DirectoryInfo(dir).EnumerateFileSystemInfos())
        {
            if (!allowed.Contains(item.FullName) || (item.Attributes & FileAttributes.ReparsePoint) != 0)
                throw new InvalidDataException(item.FullName);
            if (item is DirectoryInfo) CheckTree(item.FullName, allowed);
        }
    }

    private static bool Matches(string file, string expected)
    {
        if (!File.Exists(file)) return false;
        using (var stream = File.OpenRead(file)) return Digest(stream) == expected;
    }

    internal static string Prepare(string root, SecurityIdentifier owner)
    {
        SecureRoot(root, owner);
        using (var manifest = Bundle.GetManifestResourceStream("files.sha256"))
        using (var payload = Bundle.GetManifestResourceStream("runtime.zip"))
        using (var zip = new ZipArchive(payload, ZipArchiveMode.Read))
        {
            string dir = Path.Combine(root, Digest(manifest).Substring(0, 24));
            manifest.Position = 0;
            var expected = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var allowed = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            using (var reader = new StreamReader(manifest))
            {
                string line;
                while ((line = reader.ReadLine()) != null)
                {
                    string name = line.Substring(65);
                    string file = Path.GetFullPath(Path.Combine(dir, name));
                    if (name.Contains(":") || Path.IsPathRooted(name) ||
                        !file.StartsWith(dir + "\\", StringComparison.OrdinalIgnoreCase) ||
                        !allowed.Add(file))
                        throw new InvalidDataException(name);
                    expected.Add(name, line.Substring(0, 64));
                    for (var parent = Path.GetDirectoryName(file); parent != dir;
                         parent = Path.GetDirectoryName(parent))
                        allowed.Add(parent);
                }
            }

            if (!expected.ContainsKey("LinkEcho.exe") || zip.Entries.Count != expected.Count)
                throw new InvalidDataException("runtime.zip");

            using (Lock(Path.Combine(root, "runtime.lock")))
            {
                if ((Directory.CreateDirectory(dir).Attributes & FileAttributes.ReparsePoint) != 0)
                    throw new UnauthorizedAccessException(dir);
                CheckTree(dir, allowed);
                foreach (var entry in zip.Entries)
                {
                    string hash;
                    if (!expected.TryGetValue(entry.FullName, out hash))
                        throw new InvalidDataException(entry.FullName);
                    expected.Remove(entry.FullName);
                    string file = Path.Combine(dir, entry.FullName);
                    if (Matches(file, hash)) continue;

                    Directory.CreateDirectory(Path.GetDirectoryName(file));
                    // Keep incomplete writes outside the DLL search directory.
                    string temp = Path.Combine(root, "pending.tmp");
                    try
                    {
                        using (var input = entry.Open())
                        using (var output = File.Create(temp))
                            input.CopyTo(output);
                        if (!Matches(temp, hash)) throw new InvalidDataException(entry.FullName);
                        if (File.Exists(file)) File.Replace(temp, file, null);
                        else File.Move(temp, file);
                    }
                    finally { File.Delete(temp); }
                }
            }
            return dir;
        }
    }

    internal static void Launch(string dir)
    {
        using (Process.Start(new ProcessStartInfo(Path.Combine(dir, "LinkEcho.exe")) {
            WorkingDirectory = dir, UseShellExecute = false
        })) { }
    }

    [STAThread]
    private static int Main()
    {
        try
        {
            string root = Path.Combine(Environment.GetFolderPath(
                Environment.SpecialFolder.CommonApplicationData), "LinkEcho.Runtime");
            Launch(Prepare(root, new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null)));
            return 0;
        }
        catch (Exception ex)
        {
            bool zh = System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "zh";
            MessageBox.Show((zh ? "无法启动 LinkEcho，请检查运行缓存和磁盘空间。" :
                "Unable to start LinkEcho. Check the runtime cache and available space.") +
                "\n\n" + ex.Message, "LinkEcho", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
