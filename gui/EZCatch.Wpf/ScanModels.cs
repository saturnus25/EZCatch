using static EZCatch.Wpf.UiLanguage;
using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace EZCatch.Wpf;

internal sealed record ReportData(Finding[] Findings, string[] Roots, ScanWarning[]? Warnings,
    bool RuntimeChecked, MinecraftInstance[]? Instances)
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower
    };

    public static async Task<ReportData> ReadAsync(string directory, CancellationToken cancellation)
    {
        await using var stream = File.OpenRead(Path.Combine(directory, "informe.json"));
        if (stream.Length > 144 * 1024 * 1024)
            throw new InvalidDataException(L("El informe supera el límite de lectura.", "The report exceeds the reading limit."));
        using var json = await JsonDocument.ParseAsync(stream, cancellationToken: cancellation);
        if (json.RootElement.GetProperty("schema_version").GetInt32() != 1)
            throw new InvalidDataException(L("La versión del informe no es compatible.", "The report version is incompatible."));
        return json.RootElement.Deserialize<ReportData>(JsonOptions)
            ?? throw new InvalidDataException(L("No se pudo leer el informe.", "Could not read the report."));
    }
}

internal sealed record Finding(string Id, string? Path, string Name, string Artifact, string Confidence, Evidence[] Evidence, int[]? InstancePids)
{
    [JsonIgnore] public string FamiliesLabel => string.Join(" · ", Evidence.Select(entry => entry.DisplayName).Distinct());
    [JsonIgnore] public string MethodsLabel => string.Join(" · ", Evidence.Select(entry => entry.MethodLabel).Distinct());
    [JsonIgnore] public string InstanceLabel => InstancePids is { Length: > 0 }
        ? $"{L("Carpeta de instancia", "Instance folder")} · PID {string.Join(", ", InstancePids)}" : "";
    [JsonIgnore] public string LocationLabel => Path ?? Name;
    [JsonIgnore] public string DirectoryLabel
    {
        get
        {
            if (Path is null)
                return Artifact == "process" ? L("Proceso", "Process") : "";
            var parent = System.IO.Path.GetDirectoryName(Path);
            var grandparent = parent is null ? null : System.IO.Path.GetDirectoryName(parent);
            if (parent is null || grandparent is null || string.IsNullOrEmpty(System.IO.Path.GetFileName(grandparent)))
                return parent ?? Path;
            return System.IO.Path.Combine(System.IO.Path.GetFileName(grandparent), System.IO.Path.GetFileName(parent));
        }
    }
    [JsonIgnore] public string ConfidenceLabel => Confidence switch
    {
        "confirmed" => L("Confirmada", "Confirmed"),
        "high" => L("Alta", "High"),
        "medium" => L("Media", "Medium"),
        _ => L("Baja", "Low")
    };
    [JsonIgnore] public int ConfidenceRank => Confidence switch
    {
        "confirmed" => 4,
        "high" => 3,
        "medium" => 2,
        _ => 1
    };
}

internal sealed record Evidence(string Family, string RuleId, string Category, string? PatternType, string? Description, string? Criterion,
    string? Status, int? InstancePid, string? Observed, string? JarEntry, string? ArchiveMember, string? Confidence, string? Limitation, ModuleDetails? Module)
{
    [JsonIgnore] public string DisplayName => Module?.Name ?? Family;
    [JsonIgnore] public string CategoriesLabel => Module is null ? "" : string.Join(" · ", Module.Categories.Select(category => category switch
    {
        "combat" => L("Combate", "Combat"), "movement" => L("Movimiento", "Movement"), "render" => "Render",
        "misc" => L("Varios", "Miscellaneous"), "legit_ghost" => "Legit / Ghost", _ => category
    }));

    [JsonIgnore] public string ConfidenceLabel => Confidence switch
    {
        "confirmed" => L("Confirmada", "Confirmed"), "high" => L("Alta", "High"), "medium" => L("Media", "Medium"),
        "low" => L("Baja", "Low"), _ => ""
    };

    [JsonIgnore] public string MethodLabel => (Category, PatternType) switch
    {
        ("sha256", _) => "SHA-256",
        ("jar_metadata", _) => L("Metadatos JAR", "JAR metadata"),
        ("jar_content", _) => L("Contenido JAR", "JAR content"),
        ("module", _) => L("Módulo genérico", "Generic module"),
        ("log_pattern", "word") => L("Registro por palabra", "Log word match"),
        ("log_pattern", "regex") => L("Registro por regex", "Log regex match"),
        (_, "word") => L("Palabra", "Word"),
        (_, "regex") => "Regex",
        ("path", _) => L("Ruta exacta", "Exact path"),
        ("filename", _) => L("Nombre exacto", "Exact name"),
        ("log_pattern", _) => L("Registro", "Log"),
        ("process", _) => L("Proceso", "Process"),
        _ => L("Coincidencia", "Match")
    };

    [JsonIgnore] public string StatusLabel => Status switch
    {
        "disk" => Module is null ? L("Cliente encontrado en disco", "Client artifact on disk") : L("Indicio de módulo en disco", "Module trace on disk"),
        "historical" => L("Rastro histórico", "Historical trace"),
        "active_startup" => $"{L("Mod declarado en el arranque activo", "Mod declared at active startup")} · PID {InstancePid}",
        "verified_loaded" => $"{L("Evento de carga JVM", "JVM class-load event")} · PID {InstancePid}",
        "jvm_snapshot" => $"{L("Clase observada mediante jcmd", "Class observed through jcmd")} · PID {InstancePid}",
        "visible_process" => L("Proceso visible", "Visible process"),
        _ => ""
    };

    [JsonIgnore] public string ObservationLabel => string.Join(" · ",
        new[] { ArchiveMember, JarEntry, Observed, Module?.OriginJar }.Where(value => !string.IsNullOrEmpty(value)));

    [JsonIgnore] public string Headline => $"{Family} · {MethodLabel} · {RuleId}";

    public bool MatchesMethod(string method) => method switch
    {
        "known" => !string.IsNullOrEmpty(Family),
        "loaded" => Status is "verified_loaded" or "jvm_snapshot",
        "historical" => Status == "historical",
        "word" or "regex" => PatternType == method,
        "path" or "filename" => Category == method && PatternType is null or "exact",
        _ => Category == method
    };
}

internal sealed record ModuleDetails(string Name, string[] Categories, string? OriginJar);

internal sealed record ScanWarning(string? Path, string Message)
{
    public string Details => Path is null ? Message : $"{Message}\n{Path}";
}

internal sealed record JcmdDiagnostic(string? JavaVersion, string? JcmdVersion, string? Command,
    string Status, string Message, long DurationMs, int ClassesExamined, int ModuleMatches)
{
    [JsonIgnore] public string Summary
    {
        get
        {
            string java = JavaVersion is null ? "" : $" · Java {JavaVersion}";
            string command = Command is null ? "" : $" · {Command}";
            string counts = ClassesExamined == 0 ? "" : $" · {ClassesExamined:N0} {L("clases", "classes")} · {ModuleMatches:N0} {L("coincidencias", "matches")} · {DurationMs:N0} ms";
            return $"jcmd{java}{command}{counts}. {Message}";
        }
    }
}

internal sealed record MinecraftInstance(int Pid, DateTimeOffset StartedAt, string? GameDir,
    string? Launcher, string? LauncherSource, string? ProfileFile, string? LaunchVersion, string? GameVersion, string Loader,
    string? LoaderVersion, string? LoaderVersionSource,
    string? StartupLog, string Correlation, JcmdDiagnostic? Jcmd)
{
    [JsonIgnore] public string Title => $"PID {Pid} · {StartedAt.ToLocalTime():g}";
    [JsonIgnore] public string? JcmdSummary => Jcmd?.Summary;

    [JsonIgnore] public string Versions
    {
        get
        {
            string loader = Loader == "Unknown" ? L("Cargador no identificado", "Unknown loader") : Loader;
            string? game = GameVersion is null ? null : $"Minecraft {GameVersion}";
            string? launch = LaunchVersion is null || LaunchVersion == GameVersion ? null : $"{L("Perfil", "Profile")} {LaunchVersion}";
            string? version = LoaderVersionSource switch
            {
                "FancyModLoader" => $"FancyModLoader {LoaderVersion}",
                "perfil" => $"{LoaderVersion} ({L("perfil", "profile")})",
                _ => LoaderVersion
            };
            string? launcher = LauncherSource switch
            {
                "directory" => $"{Launcher} ({L("ruta", "directory")})",
                "parent_process" => $"{Launcher} ({L("proceso padre", "parent process")})",
                _ => Launcher
            };
            return string.Join(" · ", new[] { (loader + " " + version).TrimEnd(), game, launch, launcher }
                .Where(value => !string.IsNullOrEmpty(value)));
        }
    }

    [JsonIgnore] public string CorrelationLabel => Correlation switch
    {
        "directory_shared" => L("Carpeta compartida entre instancias", "Folder shared by multiple instances"),
        "startup_matched" => L("Registro de arranque correlacionado", "Startup log matched"),
        "startup_unavailable" => L("Arranque sin correlación verificable", "Startup log could not be matched"),
        "process_ended" => L("Instancia cerrada durante el análisis", "Instance closed during the scan"),
        "process_unconfirmed" => L("Instancia sin confirmar al finalizar", "Instance unconfirmed at the end of the scan"),
        _ => L("Carpeta no identificada o inaccesible", "Folder unknown or inaccessible")
    };
}
