using static EZCatch.Wpf.UiLanguage;
using Microsoft.Win32;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

namespace EZCatch.Wpf;

public partial class MainWindow
{
    private bool exportBusy;
    private bool reportExported;
    private bool splitReview;
    private ReviewView reviewView;
    private enum ReviewView { List, Evidence, Warnings, Instances }
    private bool resettingFilters;
    private Task export = Task.CompletedTask;
    private string? reportPath;
    private ReportData? report;
    private ICollectionView? findingsView;

    private void Filters_Changed(object sender, RoutedEventArgs e)
    {
        if (findingsView is null || resettingFilters)
            return;
        findingsView.Refresh();
        UpdateFindingsDisplay();
    }

    private void ClearFilters_Click(object sender, RoutedEventArgs e)
    {
        resettingFilters = true;
        SearchBox.Clear();
        ConfidencePicker.SelectedIndex = 0;
        MethodPicker.SelectedIndex = 0;
        resettingFilters = false;
        Filters_Changed(sender, e);
        SearchBox.Focus();
    }

    private void UpdateFindingsDisplay()
    {
        int count = FindingsGrid.Items.Count;
        int total = report?.Findings.Length ?? 0;
        VisibleCount.Text = $"{FormatCount(count)} {L("de", "of")} {FormatCount(total)} {(total == 1 ? L("hallazgo visible", "visible finding") : L("hallazgos visibles", "visible findings"))}";
        ClearFiltersButton.IsEnabled = !string.IsNullOrEmpty(SearchBox.Text.Trim())
            || ConfidencePicker.SelectedIndex > 0 || MethodPicker.SelectedIndex > 0;
        bool visible = count > 0;
        EmptyStateText.Text = report?.Findings.Length > 0
            ? L("Ningún hallazgo coincide con los filtros.", "No findings match the filters.")
            : L("No hubo coincidencias en el alcance revisado.", "No matches in the scanned scope.");
        EmptyState.Visibility = visible ? Visibility.Collapsed : Visibility.Visible;
        if (visible && FindingsGrid.SelectedItem is null)
            FindingsGrid.SelectedIndex = 0;
    }

    private void ViewInstances_Click(object sender, RoutedEventArgs e)
    {
        reviewView = ReviewView.Instances;
        ApplyReviewView();
        InspectorBackButton.Focus();
    }

    private void ViewWarnings_Click(object sender, RoutedEventArgs e)
    {
        if (report?.Warnings is not { Length: > 0 })
            return;
        reviewView = ReviewView.Warnings;
        ApplyReviewView();
        WarningList.Focus();
    }

    private void Inspect_Click(object sender, RoutedEventArgs e)
    {
        if (FindingsGrid.SelectedItem is not Finding)
            return;
        reviewView = ReviewView.Evidence;
        ApplyReviewView();
        if (!splitReview)
            InspectorBackButton.Focus();
    }

    private void InspectorBack_Click(object sender, RoutedEventArgs e) => ReturnToFindings();

    private void ReturnToFindings()
    {
        reviewView = ReviewView.List;
        ApplyReviewView();
        FindingsGrid.Focus();
    }

    private void FindingsGrid_DoubleClick(object sender, MouseButtonEventArgs e)
    {
        if (e.OriginalSource is DependencyObject element && ItemsControl.ContainerFromElement(FindingsGrid, element) is DataGridRow)
            Inspect_Click(sender, e);
    }

    private void FindingsGrid_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter && Keyboard.Modifiers == ModifierKeys.None && FindingsGrid.SelectedItem is Finding)
        {
            e.Handled = true;
            Inspect_Click(sender, e);
        }
    }

    private void ResultsContent_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (sender is not Grid { Parent: Border card } content)
            return;

        // Clip the contents to the inner edge of the card's stroke.
        double radius = Math.Max(0, card.CornerRadius.BottomLeft - card.BorderThickness.Left / 2);
        var clip = new RectangleGeometry(new Rect(e.NewSize), radius, radius);
        clip.Freeze();
        content.Clip = clip;
    }

    private void FindingsGrid_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (!e.WidthChanged || FindingsGrid.Columns.Count != 4 || e.NewSize.Width <= 0)
            return;
        var columns = FindingsGrid.Columns;
        double extra = Math.Max(0, e.NewSize.Width - SystemParameters.VerticalScrollBarWidth - 2
            - columns.Sum(column => column.MinWidth));
        columns[0].Width = new DataGridLength(columns[0].MinWidth + Math.Floor(extra * .52));
        columns[1].Width = new DataGridLength(columns[1].MinWidth + Math.Floor(extra * .22));
        columns[2].Width = new DataGridLength(columns[2].MinWidth + Math.Floor(extra * .26));
    }

    private void Finding_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (CopyPathButton is null)
            return;
        var finding = FindingsGrid.SelectedItem as Finding;
        InspectButton.IsEnabled = finding is not null;
        LocationButton.IsEnabled = CopyPathButton.IsEnabled = finding?.Path is not null;
        FindingDetails.ScrollToTop();
        ApplyReviewView();
    }

    private void CopyPath_Click(object sender, RoutedEventArgs e)
    {
        if (FindingsGrid.SelectedItem is not Finding { Path: { } path })
            return;
        try
        {
            Clipboard.SetText(path);
            SetScanState(L("Ruta copiada.", "Path copied."), "ready");
        }
        catch (ExternalException)
        {
            SetScanState(L("No se pudo usar el portapapeles. Puedes seleccionar la ruta en el campo Ubicación.", "Could not access the clipboard. Select the path in the Location field to copy it."), "warning");
        }
    }

    private void OpenLocation_Click(object sender, RoutedEventArgs e)
    {
        if (report is null || FindingsGrid.SelectedItem is not Finding finding)
            return;
        try
        {
            ExplorerLocation.Open(finding, report.Roots);
        }
        catch (Exception error)
        {
            SetScanState($"{L("No se pudo abrir la ubicación.", "Could not open the location.")} {error.Message}", "error");
        }
    }

    private bool FilterFinding(object item)
    {
        if (item is not Finding finding)
            return false;
        string query = SearchBox.Text.Trim();
        string confidence = SelectedTag(ConfidencePicker);
        string method = SelectedTag(MethodPicker);
        return (confidence.Length == 0 || finding.Confidence == confidence)
            && (method.Length == 0 || finding.Evidence.Any(entry => entry.MatchesMethod(method)))
            && (query.Length == 0 || finding.LocationLabel.Contains(query, StringComparison.CurrentCultureIgnoreCase)
                || finding.Name.Contains(query, StringComparison.CurrentCultureIgnoreCase)
                || finding.Evidence.Any(entry => entry.DisplayName.Contains(query, StringComparison.CurrentCultureIgnoreCase)
                    || entry.RuleId.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || entry.Observed?.Contains(query, StringComparison.OrdinalIgnoreCase) == true
                    || entry.CategoriesLabel.Contains(query, StringComparison.CurrentCultureIgnoreCase)));
    }

    private void Report_Click(object sender, RoutedEventArgs e)
    {
        if (reportPath is not null && report is not null)
            new ReportWindow(reportPath, report, engine.WebViewData) { Owner = this }.Show();
    }

    private void Export_Click(object sender, RoutedEventArgs e) => export = ExportAsync();

    private async Task ExportAsync()
    {
        string? source = reportPath;
        if (source is null)
            return;
        var dialog = new OpenFolderDialog { Title = L("Elegir destino para los informes HTML y JSON", "Choose a destination for the HTML and JSON reports") };
        if (dialog.ShowDialog(this) == true)
            await ExportToAsync(source, dialog.FolderName);
    }

    private async Task ExportToAsync(string source, string folder)
    {
        exportBusy = true;
        UpdateControls();
        try
        {
            string destination = await Task.Run(() =>
            {
                string suffix = Guid.NewGuid().ToString("N")[..8];
                string temporary = Path.Combine(folder, ".ezcatch-export-" + suffix);
                string final = Path.Combine(folder, $"EZCatch-{DateTime.Now:yyyyMMdd-HHmmss}-{suffix}");
                Directory.CreateDirectory(temporary);
                try
                {
                    foreach (string name in new[] { "informe.html", "informe.json" })
                        File.Copy(Path.Combine(source, name), Path.Combine(temporary, name));
                    Directory.Move(temporary, final);
                    return final;
                }
                finally
                {
                    if (Directory.Exists(temporary))
                    {
                        File.Delete(Path.Combine(temporary, "informe.html"));
                        File.Delete(Path.Combine(temporary, "informe.json"));
                        Directory.Delete(temporary);
                    }
                }
            });
            if (reportPath == source)
                reportExported = true;
            SetScanState($"{L("Informes guardados en", "Reports saved to")} {destination}", "ready");
        }
        catch (Exception error)
        {
            SetScanState($"{L("No se pudo exportar.", "Export failed.")} {error.Message}", "error");
        }
        finally
        {
            exportBusy = false;
            UpdateControls();
        }
    }
}
