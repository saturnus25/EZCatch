using static EZCatch.Wpf.UiLanguage;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;

namespace EZCatch.Wpf;

internal static partial class ExplorerLocation
{
    public static void Open(Finding finding, IEnumerable<string> roots)
    {
        string path = Normalize(finding.Path ?? throw new InvalidDataException("El hallazgo no tiene ruta."));
        if (finding.Artifact != "process" && !roots.Any(root => Within(path, Normalize(root))))
            throw new InvalidDataException(L("La ruta está fuera de las carpetas del informe.", "The path is outside the report's folders."));

        string parent = Path.GetDirectoryName(path) ?? throw new InvalidDataException(L("La ruta no tiene carpeta contenedora.", "The path has no parent folder."));
        EnsureSafeDirectories(parent);
        FileAttributes? attributes;
        try { attributes = File.GetAttributes(path); }
        catch (FileNotFoundException) { attributes = null; }
        catch (DirectoryNotFoundException) { attributes = null; }

        if (attributes is not { } current)
        {
            OpenDirectory(parent);
            return;
        }
        if (current.HasFlag(FileAttributes.ReparsePoint))
            throw new InvalidDataException(L("La ubicación se convirtió en un punto de reanálisis.", "The location has become a reparse point."));
        if (current.HasFlag(FileAttributes.Directory))
        {
            OpenDirectory(path);
            return;
        }

        Marshal.ThrowExceptionForHR(ParseDisplayName(path, IntPtr.Zero, out var item, 0, out _));
        try
        {
            Marshal.ThrowExceptionForHR(OpenFolderAndSelectItems(item, 0, IntPtr.Zero, 0));
        }
        finally
        {
            Marshal.FreeCoTaskMem(item);
        }
    }

    private static string Normalize(string value)
    {
        value = value.Replace('/', '\\');
        if (!Path.IsPathFullyQualified(value) || value.Length < 3 || !char.IsAsciiLetter(value[0])
            || value[1] != ':' || value[2] != '\\' || value.AsSpan(2).Contains(':'))
            throw new InvalidDataException(L("La ubicación debe estar en una unidad local.", "The location must be on a local drive."));
        string root = value[..3];
        if (new DriveInfo(root).DriveType is DriveType.Network or DriveType.NoRootDirectory or DriveType.Unknown)
            throw new InvalidDataException(L("La unidad de la ruta no está disponible localmente.", "The drive is unavailable locally."));
        string full = Path.GetFullPath(value);
        if (!string.Equals(Path.TrimEndingDirectorySeparator(value), Path.TrimEndingDirectorySeparator(full), StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException(L("La ubicación no está normalizada.", "The location is not normalized."));
        return full;
    }

    private static bool Within(string path, string root)
    {
        string prefix = Path.EndsInDirectorySeparator(root) ? root : root + Path.DirectorySeparatorChar;
        return path.Equals(root, StringComparison.OrdinalIgnoreCase) || path.StartsWith(prefix, StringComparison.OrdinalIgnoreCase);
    }

    private static void EnsureSafeDirectories(string path)
    {
        for (DirectoryInfo? current = new(path); current is not null; current = current.Parent)
        {
            var attributes = File.GetAttributes(current.FullName);
            if (!attributes.HasFlag(FileAttributes.Directory) || attributes.HasFlag(FileAttributes.ReparsePoint))
                throw new InvalidDataException(L("La carpeta no está disponible como ruta local ordinaria.", "The folder is unavailable as a regular local path."));
        }
    }

    private static void OpenDirectory(string directory)
    {
        var info = new ProcessStartInfo(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe"))
        {
            UseShellExecute = false
        };
        info.ArgumentList.Add(directory);
        using var started = Process.Start(info);
    }

    [DllImport("shell32.dll", EntryPoint = "SHParseDisplayName", CharSet = CharSet.Unicode)]
    private static extern int ParseDisplayName(string name, IntPtr bindContext, out IntPtr item, uint attributes, out uint actualAttributes);

    [DllImport("shell32.dll", EntryPoint = "SHOpenFolderAndSelectItems")]
    private static extern int OpenFolderAndSelectItems(IntPtr folder, uint count, IntPtr items, uint flags);
}
