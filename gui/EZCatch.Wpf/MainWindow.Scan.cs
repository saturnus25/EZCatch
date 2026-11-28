using Microsoft.Win32;
using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;

namespace EZCatch.Wpf;

public partial class MainWindow
{
    private CancellationTokenSource? scanCancellation;
    private Task startup = Task.CompletedTask;
    private Task dictionaryWork = Task.CompletedTask;
    private Task scan = Task.CompletedTask;
    private bool ready;
    private bool dictionaryBusy;
    private bool hasActiveDictionary;
    private string? selectedRoot;

    private async Task InitializeAsync()
    {
        try
        {
            await engine.InitializeAsync(lifetime.Token);
            ready = true;
            UpdateControls();
            await RunDictionaryAsync(["dictionary"]);
        }
        catch (OperationCanceledException) when (lifetime.IsCancellationRequested) { }
        catch (Exception error)
        {
            SetDictionaryState("Error", "error");
            DictionarySummary.Text = "Motor no disponible";
            DictionaryDetail.Text = error.Message;
        }
    }

    private void Refresh_Click(object sender, RoutedEventArgs e) => dictionaryWork = RunDictionaryAsync(["dictionary"]);

    private void Import_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog { Title = "Importar diccionario", Filter = "Diccionario JSON (*.json)|*.json", CheckFileExists = true };
        if (dialog.ShowDialog(this) == true)
            dictionaryWork = RunDictionaryAsync(["import-dictionary", dialog.FileName]);
    }

    private void Default_Click(object sender, RoutedEventArgs e) => dictionaryWork = RunDictionaryAsync(["use-default-dictionary"]);

    private async Task RunDictionaryAsync(string[] arguments)
    {
        dictionaryBusy = true;
        SetDictionaryState("Consultando", "active");
        DictionaryDetail.Text = "Consultando el diccionario…";
        RefreshButton.IsEnabled = ImportButton.IsEnabled = DefaultButton.IsEnabled = false;
        try
        {
            await engine.RunAsync(arguments, ApplyDictionaryEvent, lifetime.Token);
        }
        catch (OperationCanceledException) when (lifetime.IsCancellationRequested) { }
        catch (Exception error)
        {
            SetDictionaryState(hasActiveDictionary ? "Revisar" : "Sin reglas", hasActiveDictionary ? "warning" : "error");
            DictionaryDetail.Text = error.Message;
        }
        finally
        {
            dictionaryBusy = false;
            if (!closing)
                UpdateControls();
        }
    }

    private void ApplyDictionaryEvent(string type, JsonElement data)
    {
        if (type != "dictionary")
            return;
        var active = data.GetProperty("active");
        hasActiveDictionary = active.ValueKind == JsonValueKind.Object;
        var warnings = data.GetProperty("warnings").EnumerateArray().Select(value => value.GetString()).ToArray();
        if (!hasActiveDictionary)
            SetDictionaryState("Sin reglas", "error");
        else if (warnings.Length > 0)
            SetDictionaryState("Revisar", "warning");
        else
            SetDictionaryState("Disponible", "ready");
        string details = "Descarga manual desde GitHub e importación local.";
        if (hasActiveDictionary)
        {
            string origin = active.GetProperty("origin").GetString() ?? "";
            DictionarySummary.Text = $"{active.GetProperty("version").GetString()} · {active.GetProperty("rules").GetInt32()} reglas · {origin}";
            if (active.TryGetProperty("module_rules", out var moduleRules) && moduleRules.GetInt32() > 0)
                DictionarySummary.Text += $" · {moduleRules.GetInt32()} módulos";
            var published = active.GetProperty("published_at").GetDateTimeOffset().ToLocalTime().ToString("d");
            details = $"Publicado el {published} · {active.GetProperty("age_days").GetInt64()} días\n{details}";
            DictionarySummary.ToolTip = active.GetProperty("source").GetString();
            DictionaryMethods.Text = "";
            if (active.TryGetProperty("rule_counts", out var counts))
                DictionaryMethods.Text = $"{counts.GetProperty("word").GetInt32()} por palabra · {counts.GetProperty("regex").GetInt32()} regex\n"
                    + $"{counts.GetProperty("exact").GetInt32()} exactas · {counts.GetProperty("sha256").GetInt32()} SHA-256";
            DefaultButton.Visibility = origin == "importado" ? Visibility.Visible : Visibility.Collapsed;
        }
        else
        {
            DictionarySummary.Text = "Búsqueda de firmas no disponible";
            DictionarySummary.ToolTip = null;
            DictionaryMethods.Text = "";
            DefaultButton.Visibility = Visibility.Collapsed;
        }
        DictionaryDetail.Text = warnings.Length == 0 ? details : $"{details}\n{string.Join("\n", warnings)}";
    }

    private void SetDictionaryState(string label, string tone)
    {
        DictionaryBadge.Tag = tone;
        DictionaryBadgeText.Text = label;
    }

    private void SetScanState(string label, string tone)
    {
        ScanBadge.Tag = tone;
        ScanStatus.Text = label;
        ScanBadge.Visibility = Visibility.Visible;
    }

    private void Choose_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFolderDialog { Title = "Elegir una carpeta de Minecraft o de análisis" };
        if (dialog.ShowDialog(this) == true)
        {
            selectedRoot = dialog.FolderName;
            SelectedPath.Text = selectedRoot;
            SelectedPath.ToolTip = selectedRoot;
            DiscoverRoots.IsChecked = false;
            UpdateControls();
        }
    }

    private void Clear_Click(object sender, RoutedEventArgs e)
    {
        selectedRoot = null;
        SelectedPath.Text = "Instancias detectadas de Minecraft";
        SelectedPath.ToolTip = null;
        DiscoverRoots.IsChecked = true;
        UpdateControls();
    }

    private void ActiveInstances_Click(object sender, RoutedEventArgs e) => UpdateControls();

    private void DiscoverRoots_Click(object sender, RoutedEventArgs e) => UpdateControls();

    private void Profile_Changed(object sender, SelectionChangedEventArgs? e)
    {
        if (ProfileDetail is null)
            return;
        ProfileDetail.Text = SelectedTag(ProfilePicker) switch
        {
            "moderate" => "Añade otras instancias, logs recientes y archivos comprimidos, incluso si se renombraron.",
            "deep" => "Amplía el recorrido y busca trazas accesibles en temporales y Prefetch.",
            _ => "Revisa carpetas de Minecraft, mods, versiones y procesos visibles."
        };
    }

    private void Scan_Click(object sender, RoutedEventArgs e)
    {
        if (ScanButton.IsEnabled && (reportPath is null || reportExported || ConfirmDiscard(
            "El informe actual sigue sin exportar. Si el nuevo análisis termina, ocupará su lugar.",
            "¿Iniciar otro análisis?")))
        {
            scan = ScanAsync();
        }
    }

    private bool ConfirmDiscard(string message, string question) =>
        MessageBox.Show(this, $"{message}\n\n{question}", "EZCatch", MessageBoxButton.YesNo,
            MessageBoxImage.Warning, MessageBoxResult.No) == MessageBoxResult.Yes;

    private async Task ScanAsync()
    {
        using var cancellation = new CancellationTokenSource();
        scanCancellation = cancellation;
        UpdateControls();
        ScanProgress.Value = 0;
        ScanProgress.IsIndeterminate = true;
        SetScanState("Preparando análisis…", "active");
        string destination = engine.NewReportPath();
        var arguments = new List<string> { "scan", "--profile", SelectedTag(ProfilePicker), "--output", destination, "--cancel-on-stdin" };
        string profileName = (ProfilePicker.SelectedItem as ComboBoxItem)?.Content as string ?? "Básico";
        bool selectedOnly = selectedRoot is not null && DiscoverRoots.IsChecked != true;
        if (!selectedOnly && ActiveInstances.IsChecked == true)
        {
            arguments.Add("--active-instances");
            if (InspectJvm.IsChecked == true)
                arguments.Add("--inspect-jvm");
            if (ReadClassLogs.IsChecked == true)
                arguments.Add("--read-class-logs");
        }
        string threads = SelectedTag(ThreadsPicker);
        if (threads.Length > 0)
            arguments.AddRange(["--threads", threads]);
        if (selectedRoot is not null)
        {
            arguments.AddRange(["--root", selectedRoot]);
            if (DiscoverRoots.IsChecked != true)
                arguments.Add("--only-selected");
        }
        try
        {
            (int Findings, int Files, int Warnings, int Workers)? totals = null;
            string resultLabel = "";
            string resultTone = "ready";
            await engine.RunAsync(arguments, (type, data) =>
            {
                ApplyDictionaryEvent(type, data);
                if (type == "progress" && !cancellation.IsCancellationRequested)
                {
                    string progress = $"{data.GetProperty("phase").GetString()} · {data.GetProperty("files").GetInt32()} archivos";
                    if (data.TryGetProperty("workers", out var workers))
                    {
                        int count = workers.GetInt32();
                        progress += $" · {count} {(count == 1 ? "hilo" : "hilos")}";
                    }
                    SetScanState(progress, "active");
                }
                if (type == "finished")
                {
                    bool cancelled = data.GetProperty("cancelled").GetBoolean();
                    bool incomplete = data.GetProperty("incomplete").GetBoolean();
                    resultLabel = cancelled ? "Cancelado" : incomplete ? "Parcial" : "Finalizado";
                    resultTone = cancelled || incomplete ? "warning" : "ready";
                    int findings = data.GetProperty("findings").GetInt32();
                    int files = data.GetProperty("files").GetInt32();
                    int warnings = data.GetProperty("warning_count").GetInt32();
                    int threadsUsed = data.TryGetProperty("workers", out var used) ? used.GetInt32() : 1;
                    totals = (findings, files, warnings, threadsUsed);
                }
            }, lifetime.Token, cancellation.Token);
            if (totals is not { } metrics)
                throw new InvalidDataException("El motor no notificó el final del análisis.");
            var completed = await ReportData.ReadAsync(destination, lifetime.Token);
            reportPath = destination;
            report = completed;
            reportExported = false;
            InstanceList.ItemsSource = completed.Instances;
            ViewInstancesButton.Visibility = completed.RuntimeChecked ? Visibility.Visible : Visibility.Collapsed;
            InstancesSummary.Text = completed.Instances is { Length: > 0 } instances
                ? $"{FormatCount(instances.Length)} {(instances.Length == 1 ? "instancia identificada" : "instancias identificadas")}. Una clase observada no acredita uso."
                : "No se identificaron instancias. Los avisos describen las limitaciones de la consulta.";
            WarningList.ItemsSource = completed.Warnings;
            ViewWarningsButton.Visibility = completed.Warnings is { Length: > 0 } ? Visibility.Visible : Visibility.Collapsed;
            int storedWarnings = completed.Warnings?.Length ?? 0;
            WarningsSummary.Text = storedWarnings < metrics.Warnings
                ? $"Se muestran {FormatCount(storedWarnings)} de {FormatCount(metrics.Warnings)} avisos."
                : $"{FormatCount(storedWarnings)} {(storedWarnings == 1 ? "aviso" : "avisos")}";
            reviewView = ReviewView.List;
            FindingsGrid.ItemsSource = completed.Findings;
            findingsView = CollectionViewSource.GetDefaultView(completed.Findings);
            findingsView.Filter = FilterFinding;
            ResultSummary.Text = selectedOnly ? $"Perfil {profileName} · Carpeta seleccionada" : $"Perfil {profileName}";
            FindingMetric.Text = FormatCount(metrics.Findings);
            FileMetric.Text = FormatCount(metrics.Files);
            WarningMetric.Text = FormatCount(metrics.Warnings);
            WarningMetric.SetResourceReference(TextBlock.ForegroundProperty, metrics.Warnings > 0 ? "SignalWarningText" : "Ink");
            WorkerMetric.Text = FormatCount(metrics.Workers);
            MetricsPanel.Visibility = Visibility.Visible;
            ApplyReviewView();
            ResultBadgeText.Text = resultLabel;
            ResultBadge.Tag = resultTone;
            ResultBadge.Visibility = Visibility.Visible;
            ScanBadge.Visibility = Visibility.Collapsed;
            if (compact)
                CompactResults.IsChecked = true;
            UpdateFindingsDisplay();
            ScanProgress.Value = cancellation.IsCancellationRequested ? 0 : 100;
        }
        catch (OperationCanceledException) when (lifetime.IsCancellationRequested) { }
        catch (Exception error)
        {
            SetScanState(hasActiveDictionary ? error.Message : $"{error.Message} Importa un dictionary.json válido.", "error");
        }
        finally
        {
            scanCancellation = null;
            ScanProgress.IsIndeterminate = false;
            UpdateControls();
        }
    }

    private void Cancel_Click(object sender, RoutedEventArgs e)
    {
        CancelButton.IsEnabled = false;
        SetScanState("Cancelando…", "warning");
        scanCancellation?.Cancel();
    }
}
