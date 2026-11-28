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
            throw new InvalidDataException("El informe supera el límite de lectura.");
        using var json = await JsonDocument.ParseAsync(stream, cancellationToken: cancellation);
        if (json.RootElement.GetProperty("schema_version").GetInt32() != 1)
            throw new InvalidDataException("La versión del informe no es compatible.");
        return json.RootElement.Deserialize<ReportData>(JsonOptions)
            ?? throw new InvalidDataException("No se pudo leer el informe.");
    }
}

internal sealed record Finding(string Id, string? Path, string Name, string Artifact, string Confidence, Evidence[] Evidence, int[]? InstancePids)
{
    [JsonIgnore] public string FamiliesLabel => string.Join(" · ", Evidence.Select(entry => entry.DisplayName).Distinct());
    [JsonIgnore] public string MethodsLabel => string.Join(" · ", Evidence.Select(entry => entry.MethodLabel).Distinct());
    [JsonIgnore] public string InstanceLabel => InstancePids is { Length: > 0 }
        ? $"Carpeta de instancia · PID {string.Join(", ", InstancePids)}" : "";
    [JsonIgnore] public string LocationLabel => Path ?? Name;
    [JsonIgnore] public string DirectoryLabel
    {
        get
        {
            if (Path is null)
                return Artifact == "process" ? "Proceso" : "";
            var parent = System.IO.Path.GetDirectoryName(Path);
            var grandparent = parent is null ? null : System.IO.Path.GetDirectoryName(parent);
            if (parent is null || grandparent is null || string.IsNullOrEmpty(System.IO.Path.GetFileName(grandparent)))
                return parent ?? Path;
            return System.IO.Path.Combine(System.IO.Path.GetFileName(grandparent), System.IO.Path.GetFileName(parent));
        }
    }
    [JsonIgnore] public string ConfidenceLabel => Confidence switch
    {
        "confirmed" => "Confirmada",
        "high" => "Alta",
        "medium" => "Media",
        _ => "Baja"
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
        "combat" => "Combate", "movement" => "Movimiento", "render" => "Render",
        "misc" => "Varios", "legit_ghost" => "Legit / Ghost", _ => category
    }));

    [JsonIgnore] public string ConfidenceLabel => Confidence switch
    {
        "confirmed" => "Confirmada", "high" => "Alta", "medium" => "Media",
        "low" => "Baja", _ => ""
    };

    [JsonIgnore] public string MethodLabel => (Category, PatternType) switch
    {
        ("sha256", _) => "SHA-256",
        ("jar_metadata", _) => "Metadatos JAR",
        ("jar_content", _) => "Contenido JAR",
        ("module", _) => "Módulo genérico",
        ("log_pattern", "word") => "Registro por palabra",
        ("log_pattern", "regex") => "Registro por regex",
        (_, "word") => "Palabra",
        (_, "regex") => "Regex",
        ("path", _) => "Ruta exacta",
        ("filename", _) => "Nombre exacto",
        ("log_pattern", _) => "Registro",
        ("process", _) => "Proceso",
        _ => "Coincidencia"
    };

    [JsonIgnore] public string StatusLabel => Status switch
    {
        "disk" => Module is null ? "Cliente encontrado en disco" : "Indicio de módulo en disco",
        "historical" => "Rastro histórico",
        "active_startup" => $"Mod declarado en el arranque activo · PID {InstancePid}",
        "verified_loaded" => $"Evento de carga JVM · PID {InstancePid}",
        "jvm_snapshot" => $"Clase observada mediante jcmd · PID {InstancePid}",
        "visible_process" => "Proceso visible",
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
            string counts = ClassesExamined == 0 ? "" : $" · {ClassesExamined:N0} clases · {ModuleMatches:N0} coincidencias · {DurationMs:N0} ms";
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
            string loader = Loader == "Unknown" ? "Cargador no identificado" : Loader;
            string? game = GameVersion is null ? null : $"Minecraft {GameVersion}";
            string? launch = LaunchVersion is null || LaunchVersion == GameVersion ? null : $"Perfil {LaunchVersion}";
            string? version = LoaderVersionSource switch
            {
                "FancyModLoader" => $"FancyModLoader {LoaderVersion}",
                "perfil" => $"{LoaderVersion} (perfil)",
                _ => LoaderVersion
            };
            string? launcher = LauncherSource switch
            {
                "directory" => $"{Launcher} (ruta)",
                "parent_process" => $"{Launcher} (proceso padre)",
                _ => Launcher
            };
            return string.Join(" · ", new[] { (loader + " " + version).TrimEnd(), game, launch, launcher }
                .Where(value => !string.IsNullOrEmpty(value)));
        }
    }

    [JsonIgnore] public string CorrelationLabel => Correlation switch
    {
        "directory_shared" => "Carpeta compartida entre instancias",
        "startup_matched" => "Registro de arranque correlacionado",
        "startup_unavailable" => "Arranque sin correlación verificable",
        "process_ended" => "Instancia cerrada durante el análisis",
        "process_unconfirmed" => "Instancia sin confirmar al finalizar",
        _ => "Carpeta no identificada o inaccesible"
    };
}
