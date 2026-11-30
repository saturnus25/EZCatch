using System.Globalization;
using System.IO;
using System.Resources;
using System.Windows.Markup;

namespace EZCatch.Wpf;

internal static class UiLanguage
{
    private static readonly ResourceManager Strings = new("EZCatch.Wpf.UiStrings", typeof(UiLanguage).Assembly);
    private static string PreferencePath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "EZCatch", "language.txt");

    internal static string Code { get; private set; } = "es";
    internal static bool IsEnglish => Code == "en";
    internal static CultureInfo Culture { get; private set; } = CultureInfo.GetCultureInfo("es-ES");

    internal static void Load(string? path = null)
    {
        path ??= PreferencePath;
        Code = "es";
        try
        {
            if (File.Exists(path) && new FileInfo(path).Length <= 8
                && File.ReadAllText(path).Trim() == "en")
                Code = "en";
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }

        Culture = CultureInfo.GetCultureInfo(IsEnglish ? "en-US" : "es-ES");
        CultureInfo.CurrentCulture = Culture;
        CultureInfo.CurrentUICulture = Culture;
    }

    internal static void Save(string language, string? path = null)
    {
        if (language is not ("es" or "en"))
            throw new ArgumentOutOfRangeException(nameof(language));

        path ??= PreferencePath;
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        string temporary = path + "." + Guid.NewGuid().ToString("N");
        try
        {
            File.WriteAllText(temporary, language);
            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            File.Delete(temporary);
        }
    }

    internal static string L(string spanish, string english) => IsEnglish ? english : spanish;

    internal static string Text(string key) => Strings.GetString(key, Culture)
        ?? throw new MissingManifestResourceException($"Missing UI string {key}.");
}

[MarkupExtensionReturnType(typeof(string))]
public sealed class UiTextExtension(string key) : MarkupExtension
{
    public override object ProvideValue(IServiceProvider serviceProvider) => UiLanguage.Text(key);
}
